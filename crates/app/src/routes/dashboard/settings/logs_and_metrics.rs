//! `/dashboard/settings/logs-and-metrics` · `apps/dokploy/src/routes/dashboard/settings/logs-and-metrics.tsx`
//!
//! `beforeLoad`: os membros (`role === "member"`, tamén se falla `user.get`) van a "/".
//! A páxina pinta `ShowTelemetryProviders` e `ShowServers` (`flex flex-col gap-4 w-full`);
//! as dúas comparten as queries `telemetryProvider.all` e `serverStatus`, así que a primeira
//! leva unha referencia á segunda para invalidalas.

use dokploy_api::routers::user;
use gpui_kit::*;

use crate::components::dashboard::settings::logs_and_metrics::show_servers::ShowServers;
use crate::components::dashboard::settings::logs_and_metrics::show_telemetry_providers::ShowTelemetryProviders;
use crate::router::{self, Route};
use crate::utils::api;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| LogsAndMetricsPage::new(window, cx)).into()
}

struct LogsAndMetricsPage {
    providers: Entity<ShowTelemetryProviders>,
    servers: Entity<ShowServers>,
    _before_load: Task<()>,
}

impl LogsAndMetricsPage {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let auth = api::call(cx, |c| async move { user::get(&c).await });
        let before_load = cx.spawn_in(window, async move |this, cx| {
            let role = auth.await.map(|a| a.role).unwrap_or_else(|_| "member".into());
            if role == "member" {
                this.update_in(cx, |_, window, cx| router::navigate(Route::Home, window, cx)).ok();
            }
        });
        let servers = cx.new(ShowServers::new);
        let weak = servers.downgrade();
        Self {
            providers: cx.new(|cx| ShowTelemetryProviders::new(weak, cx)),
            servers,
            _before_load: before_load,
        }
    }
}

impl Render for LogsAndMetricsPage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .child(self.providers.clone())
            .child(self.servers.clone())
    }
}
