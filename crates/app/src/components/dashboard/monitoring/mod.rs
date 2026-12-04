//! ≈ `apps/dokploy/src/components/dashboard/monitoring`
//!
//! - `free/`: a monitorización gratuíta (`/dashboard/monitoring` co host e a pestana
//!   Monitoring dos servizos).
//! - `paid/`: a de pago, que as páxinas de servizo usan cando o servizo está nun servidor
//!   remoto de Dokploy Cloud (`data.serverId && isCloud`). Na páxina global depende dun
//!   interruptor comentado en Dokploy, así que alí nunca se mostra.

pub mod free;
pub mod paid;

use dokploy_api::routers::{self as routers, settings};
use dokploy_api::schema::ServiceKind;
use dokploy_api::schema::service::ServiceOne;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::Value;

use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};
use crate::router::Route;
use crate::utils::api;
use free::container::show_free_compose_monitoring::compose_free_monitoring;
use free::container::show_free_container_monitoring::ContainerFreeMonitoring;
use paid::container::show_paid_compose_monitoring::compose_paid_monitoring;
use paid::container::show_paid_container_monitoring::ContainerPaidMonitoring;

/// Monta a pestana "Monitoring" para o servizo da ruta (`Route::Service { kind, service_id, .. }`).
///
/// Como en `services/<tipo>/$id.tsx`: con `serverId` e en cloud, a de pago
/// (`ContainerPaidMonitoring` / `ComposePaidMonitoring`); se non, a gratuíta
/// (`ContainerFreeMonitoring` / `ComposeFreeMonitoring`). Vale para application, compose
/// e as bases de datos.
pub fn tab(route: &Route, window: &mut Window, cx: &mut App) -> AnyView {
    let Route::Service { kind, service_id, .. } = route else {
        unreachable!("a pestana Monitoring só se monta en rutas de servizo")
    };
    let (kind, id) = (*kind, service_id.clone());
    cx.new(|cx| MonitoringTab::new(kind, id, window, cx)).into()
}

struct MonitoringTab {
    compose: bool,
    content: Option<AnyView>,
}

/// `` `http://${server.ipAddress}:${server.metricsConfig.server.port}` `` (ou o local) e o token.
fn metrics_endpoint(service: &ServiceOne) -> (String, String) {
    let config = service.server.as_ref().map(|s| &s.metrics_config);
    let field = |key: &str| {
        config
            .and_then(|c| c.pointer(&format!("/server/{key}")))
            .map(|v| match v {
                Value::String(s) => s.clone(),
                Value::Null => "undefined".into(),
                other => other.to_string(),
            })
    };
    let base_url = if service.server_id.is_some() {
        let ip = service.server.as_ref().map(|s| s.ip_address.clone()).unwrap_or_else(|| "undefined".into());
        format!("http://{ip}:{}", field("port").unwrap_or_else(|| "undefined".into()))
    } else {
        "http://localhost:4500".into()
    };
    (base_url, field("token").filter(|t| t != "undefined").unwrap_or_default())
}

impl MonitoringTab {
    fn new(kind: ServiceKind, id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let service_id = id.clone();
        let one = api::call(cx, move |c| async move { routers::one(&c, kind, &service_id).await });
        let is_cloud = api::call(cx, |c| async move { settings::is_cloud(&c).await });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(service) = one.await else { return };
            let is_cloud = is_cloud.await.unwrap_or(false);
            this.update_in(cx, |this, window, cx| {
                this.content = Some(build(kind, id, service, is_cloud, window, cx));
                cx.notify();
            })
            .ok();
        })
        .detach();
        Self {
            compose: kind == ServiceKind::Compose,
            content: None,
        }
    }
}

fn build(kind: ServiceKind, id: String, service: ServiceOne, is_cloud: bool, window: &mut Window, cx: &mut App) -> AnyView {
    let paid = service.server_id.is_some() && is_cloud;
    let (base_url, token) = metrics_endpoint(&service);
    let app_name = service.app_name.clone();
    if kind == ServiceKind::Compose {
        // `appType={data?.composeType || "docker-compose"}`
        let app_type = if service.compose_type.as_deref() == Some("stack") { "stack" } else { "docker-compose" };
        if paid {
            compose_paid_monitoring(app_name, app_type, service.server_id, base_url, token, window, cx).into()
        } else {
            compose_free_monitoring(app_name, app_type, service.server_id, Some(id), window, cx).into()
        }
    } else if paid {
        cx.new(|cx| ContainerPaidMonitoring::new(app_name, base_url, token, cx)).into()
    } else {
        cx.new(|cx| ContainerFreeMonitoring::new(app_name, "application", Some(id), window, cx)).into()
    }
}

impl Render for MonitoringTab {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // `<div className="pt-2.5"><div className="flex flex-col gap-4 border rounded-lg p-6">`
        // (en compose sen `gap-4 p-6`: o contido leva o seu `CardHeader`/`CardContent`).
        let content = match self.content.clone() {
            Some(content) => content.into_any_element(),
            None => div()
                .flex()
                .h(px(200.))
                .items_center()
                .justify_center()
                .child(icon(Lucide::LoaderCircle).text_color(color::muted_foreground()))
                .into_any_element(),
        };
        div().pt_2p5().w_full().child(
            div()
                .flex()
                .flex_col()
                .rounded(radius::lg())
                .border_1()
                .border_color(color::border())
                .when(!self.compose, |el| el.gap_4().p_6())
                .child(content),
        )
    }
}

#[cfg(test)]
mod tests {
    use dokploy_api::schema::service::{ServiceOne, ServiceServer};
    use serde_json::json;

    use super::metrics_endpoint;

    #[test]
    fn metrics_url_from_server() {
        let local = ServiceOne::default();
        assert_eq!(metrics_endpoint(&local), ("http://localhost:4500".into(), String::new()));
        let remote = ServiceOne {
            server_id: Some("s".into()),
            server: Some(ServiceServer {
                ip_address: "1.2.3.4".into(),
                metrics_config: json!({ "server": { "port": 4500, "token": "t" } }),
            }),
            ..Default::default()
        };
        assert_eq!(metrics_endpoint(&remote), ("http://1.2.3.4:4500".into(), "t".into()));
    }
}
