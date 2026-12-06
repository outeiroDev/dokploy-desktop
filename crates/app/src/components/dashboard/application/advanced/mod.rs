//! ≈ `components/dashboard/application/advanced`: a pestana "Advanced" de application
//! e as pezas que reutiliza compose (`ShowVolumes`, `ShowImport`) e as bases de datos
//! (`ShowResources`, `ShowVolumes`, `ShowClusterSettings`).
//!
//! Todas as tarxetas comparten un [`ServiceData`] (o `api.<tipo>.one` de react-query):
//! cando unha garda, recarga e as demais vense actualizadas.

pub mod cluster;
pub mod input_list;
pub mod general;
pub mod import;
pub mod ports;
pub mod redirects;
pub mod security;
pub mod show_build_server;
pub mod show_resources;
pub mod traefik;
pub mod volumes;

use std::cell::RefCell;

use dokploy_api::routers;
use dokploy_api::schema::ServiceKind;
use dokploy_api::schema::service::ServiceOne;
use futures::channel::oneshot;
use gpui_kit::*;
use serde_json::{Map, Value};

use crate::components::dashboard::application::application_query::{self, ApplicationQuery};
use crate::components::dashboard::compose::compose_query::{self, ComposeQuery};
use crate::components::dashboard::networks::assign_networks::AssignNetworks;
use crate::components::dashboard::shared::database::DatabaseStore;
use crate::router::Route;
use crate::utils::api;

/// `api.<tipo>.one({ <tipo>Id })` compartido entre as tarxetas dunha pestana.
///
/// Non pide nada pola súa conta: le a mesma query que a cabeceira da páxina
/// (`application_query`, `compose_query` ou `DatabaseStore`), así que hai unha soa
/// carga por servizo e gardar nunha tarxeta refresca tamén a cabeceira.
pub struct ServiceData {
    pub kind: ServiceKind,
    pub id: String,
    /// `data` (JSON tal cal: cada tarxeta le os seus campos).
    pub data: Option<Value>,
    source: Source,
    _observe: Subscription,
}

#[derive(Clone)]
enum Source {
    Application(Entity<ApplicationQuery>),
    Compose(Entity<ComposeQuery>),
    Database(Entity<DatabaseStore>),
}

impl Source {
    /// A query compartida do servizo (a mesma que usa a cabeceira da páxina).
    fn get(kind: ServiceKind, id: &str, cx: &mut App) -> Self {
        match kind {
            ServiceKind::Application => Source::Application(application_query::get(id, cx)),
            ServiceKind::Compose => Source::Compose(compose_query::get(id, cx)),
            _ => Source::Database(DatabaseStore::get(kind, id, cx)),
        }
    }

    /// Fallou a primeira carga (non hai `data`).
    fn error(&self, cx: &App) -> Option<String> {
        match self {
            Source::Application(q) => q.read(cx).error().map(ToString::to_string),
            Source::Compose(q) => q.read(cx).error().map(ToString::to_string),
            Source::Database(s) => s.read(cx).failed.then(|| "non se puido cargar o servizo".to_string()),
        }
    }

    /// `data` se xa chegou, ou o erro se a carga fallou; `None` mentres carga.
    fn settled(&self, cx: &App) -> Option<anyhow::Result<Value>> {
        if let Some(raw) = self.raw(cx) {
            return Some(Ok(raw));
        }
        self.error(cx).map(|e| Err(anyhow::anyhow!(e)))
    }

    fn raw(&self, cx: &App) -> Option<Value> {
        match self {
            Source::Application(q) => q.read(cx).raw().cloned(),
            Source::Compose(q) => q.read(cx).raw().cloned(),
            Source::Database(s) => s.read(cx).raw.clone(),
        }
    }
}

impl ServiceData {
    pub fn new(kind: ServiceKind, id: String, cx: &mut App) -> Entity<Self> {
        let source = Source::get(kind, &id, cx);
        cx.new(|cx| {
            let observe = match &source {
                Source::Application(q) => cx.observe(q, |this: &mut Self, _, cx| this.sync(cx)),
                Source::Compose(q) => cx.observe(q, |this: &mut Self, _, cx| this.sync(cx)),
                Source::Database(s) => cx.observe(s, |this: &mut Self, _, cx| this.sync(cx)),
            };
            let data = source.raw(cx);
            Self {
                kind,
                id,
                data,
                source,
                _observe: observe,
            }
        })
    }

    /// Copia a resposta da query e avisa ás tarxetas só se cambiou.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let raw = self.source.raw(cx);
        if raw.is_some() && raw != self.data {
            self.data = raw;
            cx.notify();
        }
    }

    /// `refetch()` / `utils.<tipo>.one.invalidate()`
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        match &self.source {
            Source::Application(q) => q.update(cx, |q, cx| q.refetch(cx)),
            Source::Compose(q) => q.update(cx, |q, cx| q.refetch(cx)),
            Source::Database(s) => s.update(cx, |s, cx| s.reload(cx)),
        }
    }

    /// Campo de `data` (`data?.<key>`), sen contar `null`.
    pub fn field(&self, key: &str) -> Option<&Value> {
        self.data.as_ref()?.get(key).filter(|v| !v.is_null())
    }

    /// `data.<key>` para deserializar unha lista (`mounts`, `ports`...); `None` mentres carga.
    pub fn list_value(&self, key: &str) -> Option<Value> {
        let value = self.data.as_ref()?.get(key).cloned().unwrap_or(Value::Null);
        Some(if value.is_null() { Value::Array(Vec::new()) } else { value })
    }
}

/// `const { data } = api.<tipo>.one.useQuery(...)` nunha pestana que só precisa o dato
/// unha vez: le a query compartida do servizo (o caché de react-query) en vez de pedir
/// outro `one`. Resolve co dato que xa hai ou co primeiro que chegue (ou co erro).
pub fn one_value(kind: ServiceKind, id: &str, cx: &mut App) -> impl Future<Output = anyhow::Result<Value>> + use<> {
    let source = Source::get(kind, id, cx);
    let (tx, rx) = oneshot::channel();
    let subscription = match source.settled(cx) {
        Some(result) => {
            tx.send(result).ok();
            None
        }
        None => {
            let tx = RefCell::new(Some(tx));
            let watched = source.clone();
            let on_notify = move |cx: &mut App| {
                if let Some(result) = watched.settled(cx)
                    && let Some(tx) = tx.borrow_mut().take()
                {
                    tx.send(result).ok();
                }
            };
            Some(match &source {
                Source::Application(q) => cx.observe(q, move |_, cx| on_notify(cx)),
                Source::Compose(q) => cx.observe(q, move |_, cx| on_notify(cx)),
                Source::Database(s) => cx.observe(s, move |_, cx| on_notify(cx)),
            })
        }
    };
    async move {
        // A query e a subscrición viven ata que chega o dato.
        let _keep = (source, subscription);
        rx.await?
    }
}

/// [`one_value`] cos campos comúns de calquera servizo (`appName`, `serverId`...).
pub fn one(kind: ServiceKind, id: &str, cx: &mut App) -> impl Future<Output = anyhow::Result<ServiceOne>> + use<> {
    let value = one_value(kind, id, cx);
    async move { Ok(serde_json::from_value(value.await?)?) }
}

/// `<tipo>.update({ <tipo>Id, ...fields })` deste servizo.
pub fn update_service(
    service: &Entity<ServiceData>,
    fields: Map<String, Value>,
    cx: &App,
) -> impl std::future::Future<Output = anyhow::Result<()>> + use<> {
    let (kind, id) = {
        let s = service.read(cx);
        (s.kind, s.id.clone())
    };
    api::call(cx, move |c| async move { routers::update(&c, kind, &id, fields).await })
}

/// Recarga o servizo despois dunha mutation.
pub fn reload(service: &Entity<ServiceData>, cx: &mut App) {
    service.update(cx, |s, cx| s.reload(cx));
}

/// A pestana: `<TabsContent value="advanced"><div className="flex flex-col gap-4 pt-2.5">`.
pub struct AdvancedTab {
    cards: Vec<AnyView>,
}

impl AdvancedTab {
    fn new(route: &Route, kind: ServiceKind, id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let service = ServiceData::new(kind, id.clone(), cx);
        let mut cards: Vec<AnyView> = Vec::new();
        match kind {
            ServiceKind::Application => {
                cards.push(cx.new(|cx| general::add_command::AddCommand::new(service.clone(), window, cx)).into());
                cards.push(
                    cx.new(|cx| cluster::show_high_availability::ShowHighAvailability::new(service.clone(), window, cx))
                        .into(),
                );
                cards.push(
                    cx.new(|cx| cluster::show_cluster_settings::ShowClusterSettings::new(service.clone(), window, cx))
                        .into(),
                );
                cards.push(
                    cx.new(|cx| show_build_server::ShowBuildServer::new(service.clone(), window, cx))
                        .into(),
                );
                cards.push(cx.new(|cx| show_resources::ShowResources::new(service.clone(), window, cx)).into());
                cards.push(cx.new(|cx| volumes::show_volumes::ShowVolumes::new(service.clone(), cx)).into());
                cards.push(cx.new(|cx| AssignNetworks::new(service.clone(), window, cx)).into());
                cards.push(cx.new(|cx| redirects::show_redirects::ShowRedirects::new(service.clone(), cx)).into());
                cards.push(cx.new(|cx| security::show_security::ShowSecurity::new(service.clone(), window, cx)).into());
                cards.push(cx.new(|cx| ports::show_port::ShowPorts::new(service.clone(), cx)).into());
                cards.push(
                    cx.new(|cx| traefik::show_traefik_config::ShowTraefikConfig::new(service.clone(), window, cx))
                        .into(),
                );
            }
            ServiceKind::Compose => {
                // Orde de `services/compose/$composeId.tsx`.
                use crate::components::dashboard::compose::advanced::{add_command, add_isolation, fresh_volumes};
                use crate::components::dashboard::networks::assign_compose_networks::AssignComposeNetworks;
                cards.push(cx.new(|cx| add_command::AddCommandCompose::new(id.clone(), window, cx)).into());
                cards.push(cx.new(|cx| volumes::show_volumes::ShowVolumes::new(service.clone(), cx)).into());
                cards.push(cx.new(|cx| import::show_import::ShowImport::new(service.clone(), window, cx)).into());
                cards.push(cx.new(|cx| AssignComposeNetworks::new(id.clone(), window, cx)).into());
                cards.push(cx.new(|cx| add_isolation::IsolatedDeploymentTab::new(id.clone(), cx)).into());
                let route = route.clone();
                cards.push(cx.new(|cx| fresh_volumes::FreshVolumes::new(route, id.clone(), cx)).into());
            }
            _ => {}
        }
        Self { cards }
    }
}

impl Render for AdvancedTab {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().gap_4().pt_2p5().w_full().children(self.cards.iter().cloned())
    }
}

/// Monta a pestana "Advanced" para o servizo da ruta (`Route::Service { kind, service_id, .. }`):
/// a de application ou a de compose (as bases de datos usan `ShowDatabaseAdvancedSettings`).
pub fn tab(route: &Route, window: &mut Window, cx: &mut App) -> AnyView {
    let Route::Service { kind, service_id, .. } = route else {
        unreachable!("a pestana Advanced só se monta en rutas de servizo")
    };
    let (kind, id) = (*kind, service_id.clone());
    cx.new(|cx| AdvancedTab::new(route, kind, id, window, cx)).into()
}

/// Texto dun campo numérico do JSON (`healthCheckSwarm.Interval`...), baleiro se non hai.
pub fn json_number_text(value: Option<&Value>) -> String {
    match value {
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    }
}

/// `z.coerce.number().optional()`: baleiro → `None`; texto non numérico → erro.
pub fn parse_number(text: &str) -> Result<Option<Value>, SharedString> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if let Ok(n) = text.parse::<i64>() {
        return Ok(Some(n.into()));
    }
    text.parse::<f64>()
        .ok()
        .and_then(serde_json::Number::from_f64)
        .map(|n| Some(Value::Number(n)))
        .ok_or_else(|| "Expected number, received nan".into())
}
