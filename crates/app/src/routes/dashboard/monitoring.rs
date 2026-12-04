//! `/dashboard/monitoring` · `apps/dokploy/src/routes/dashboard/monitoring.tsx`
//!
//! `beforeLoad`: en cloud ou sen `monitoring.read` + `docker.read` volve a Home.
//! Mentres carga `user.getMetricsToken` mostra "Loading..."; despois a
//! monitorización gratuíta do host (`ContainerFreeMonitoring appName="dokploy"`).
//! A paga (`ShowPaidMonitoring`) depende dun interruptor comentado en Dokploy,
//! así que nunca se mostra e non se porta.

use dokploy_api::routers::{settings, user};
use gpui_kit::*;

use crate::components::dashboard::monitoring::free::container::show_free_container_monitoring::ContainerFreeMonitoring;
use crate::components::ui::card::card;
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};
use crate::router::{self, Route};
use crate::utils::api;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| Monitoring::new(window, cx)).into()
}

pub struct Monitoring {
    /// `None` mentres `user.getMetricsToken` está pendente.
    content: Option<Entity<ContainerFreeMonitoring>>,
    _before_load: Task<()>,
    _load: Task<()>,
}

impl Monitoring {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // `beforeLoad`
        let is_cloud = api::call(cx, |c| async move { settings::is_cloud(&c).await });
        let permissions = api::call(cx, |c| async move { user::get_permissions(&c).await });
        let before_load = cx.spawn_in(window, async move |this, cx| {
            let allowed = match (is_cloud.await, permissions.await) {
                (Ok(false), Ok(p)) => p.can("monitoring", "read") && p.can("docker", "read"),
                _ => false,
            };
            if !allowed {
                this.update_in(cx, |_, window, cx| router::navigate(Route::Home, window, cx))
                    .ok();
            }
        });

        // `api.user.getMetricsToken.useQuery()`: só determina o estado de carga.
        let token = api::call(cx, |c| async move { user::get_metrics_token(&c).await });
        let load = cx.spawn_in(window, async move |this, cx| {
            let _ = token.await;
            this.update_in(cx, |this, window, cx| {
                this.content = Some(cx.new(|cx| {
                    ContainerFreeMonitoring::new("dokploy".into(), "application", None, window, cx)
                }));
                cx.notify();
            })
            .ok();
        });

        Self {
            content: None,
            _before_load: before_load,
            _load: load,
        }
    }
}

impl Render for Monitoring {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let sm = f32::from(viewport.width) >= 640.;

        // `<Card className="bg-sidebar p-1.5 sm:p-2.5 rounded-xl">`
        let shell = card()
            .w_full()
            .bg(color::sidebar())
            .rounded(radius::xl())
            .p(if sm { px(10.) } else { px(6.) });

        let body = match &self.content {
            None => shell.child(
                div()
                    .flex()
                    .w_full()
                    .min_h(viewport.height * 0.5)
                    .px_4()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .rounded(radius::xl())
                    .bg(color::background())
                    .shadow_md()
                    .text_color(color::muted_foreground())
                    .child("Loading... ")
                    .child(icon(Lucide::LoaderCircle)),
            ),
            Some(content) => shell.h_full().child(
                div()
                    .rounded(radius::xl())
                    .bg(color::background())
                    .shadow_md()
                    .p(if sm { px(24.) } else { px(16.) })
                    .child(content.clone()),
            ),
        };

        // `space-y-4 pb-10`
        div().flex().flex_col().gap_4().pb_10().child(body)
    }
}
