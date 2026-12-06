//! ≈ `components/dashboard/application/advanced`: a pestana "Advanced" de application
//! e as pezas que reutiliza compose (`ShowVolumes`, `ShowImport`) e as bases de datos
//! (`ShowResources`, `ShowVolumes`, `ShowClusterSettings`).
//!
//! Todas as tarxetas comparten un [`ServiceData`] (o `api.<tipo>.one` de react-query):
//! cando unha garda, recarga e as demais vense actualizadas.

pub mod cluster;
pub mod form;
pub mod general;
pub mod import;
pub mod ports;
pub mod redirects;
pub mod security;
pub mod show_build_server;
pub mod show_resources;
pub mod traefik;
pub mod volumes;

use dokploy_api::routers;
use dokploy_api::schema::ServiceKind;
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

enum Source {
    Application(Entity<ApplicationQuery>),
    Compose(Entity<ComposeQuery>),
    Database(Entity<DatabaseStore>),
}

impl Source {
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
        let source = match kind {
            ServiceKind::Application => Source::Application(application_query::get(&id, cx)),
            ServiceKind::Compose => Source::Compose(compose_query::get(&id, cx)),
            _ => Source::Database(DatabaseStore::get(kind, &id, cx)),
        };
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
