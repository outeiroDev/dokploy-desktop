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

use crate::components::shared::placeholder::pending_from;
use crate::router::Route;
use crate::utils::api;

/// `api.<tipo>.one({ <tipo>Id })` compartido entre as tarxetas dunha pestana.
pub struct ServiceData {
    pub kind: ServiceKind,
    pub id: String,
    /// `data` (JSON tal cal: cada tarxeta le os seus campos).
    pub data: Option<Value>,
    _load: Option<Task<()>>,
}

impl ServiceData {
    pub fn new(kind: ServiceKind, id: String, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| {
            let mut this = Self {
                kind,
                id,
                data: None,
                _load: None,
            };
            this.reload(cx);
            this
        })
    }

    /// `refetch()` / `utils.<tipo>.one.invalidate()`
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let (kind, id) = (self.kind, self.id.clone());
        let request = api::call(cx, move |c| async move { routers::one_value(&c, kind, &id).await });
        self._load = Some(cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(data) => this.data = Some(data),
                    Err(err) => eprintln!("dokploy-desk: {}.one: {err:#}", kind.router()),
                }
                cx.notify();
            })
            .ok();
        }));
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

/// Tarxeta dun compoñente doutra carpeta de Dokploy aínda sen portar.
fn pending_card(title: &'static str, port_from: &'static [&'static str], cx: &App) -> AnyElement {
    form::card()
        .child(crate::components::ui::card::card_header().child(form::header_text(title, "Pendente de portar")))
        .child(crate::components::ui::card::card_content().child(pending_from(port_from, cx)))
        .into_any_element()
}

/// A pestana: `<TabsContent value="advanced"><div className="flex flex-col gap-4 pt-2.5">`.
pub struct AdvancedTab {
    kind: ServiceKind,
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
        Self { kind, cards }
    }
}

impl Render for AdvancedTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut children: Vec<AnyElement> = self.cards.iter().map(|c| c.clone().into_any_element()).collect();
        // Compoñentes que Dokploy pon nesta pestana pero viven noutras carpetas.
        if self.kind == ServiceKind::Application {
            // `<AssignNetworks>` vai despois de `<ShowVolumes>`.
            children.insert(
                6,
                pending_card("Networks", &["dashboard/networks/assign-networks.tsx"], cx),
            );
        }
        div().flex().flex_col().gap_4().pt_2p5().w_full().children(children)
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
