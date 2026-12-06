//! ≈ `servers/actions/toggle-remote-servers-only.tsx`: interruptor "Remote Servers Only".

use dokploy_api::routers::settings;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;

use crate::components::dashboard::settings::web_server_settings::{self, WebServerSettingsQuery};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::components::ui::switch::switch;
use crate::globals::color;
use crate::utils::api;

const TOOLTIP: &str = "When enabled, all services (applications, databases, compose) must be deployed to a remote server. Deploying directly to the Dokploy host VM is not allowed.";

pub struct ToggleRemoteServersOnly {
    web_server: Entity<WebServerSettingsQuery>,
    _sub: Subscription,
}

impl ToggleRemoteServersOnly {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let web_server = web_server_settings::get(cx);
        let sub = cx.observe(&web_server, |_, _, cx| cx.notify());
        Self { web_server, _sub: sub }
    }

    /// `handleToggle(checked)`
    fn toggle(&mut self, checked: bool, cx: &mut Context<Self>) {
        let request = api::call(cx, move |c| async move { settings::update_remote_servers_only(&c, checked).await });
        cx.spawn(async move |_, cx| {
            let result = request.await;
            cx.update(|cx| match result {
                Ok(()) => {
                    web_server_settings::refetch(cx);
                    sonner::success("Remote Servers Only updated", None, cx);
                }
                Err(_) => {
                    sonner::error("Error updating Remote Servers Only", cx);
                }
            });
        })
        .detach();
    }
}

impl Render for ToggleRemoteServersOnly {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let enabled = self.web_server.read(cx).data.as_ref().is_some_and(|d| d.remote_servers_only);
        div()
            .flex()
            .items_center()
            .gap_4()
            .child(switch(
                "remote-servers-only",
                enabled,
                false,
                cx.listener(move |this, _, _, cx| this.toggle(!enabled, cx)),
            ))
            .child(
                div()
                    .id("remote-servers-only-label")
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(color::primary())
                    .cursor_pointer()
                    .tooltip(|window, cx| Tooltip::new(TOOLTIP).build(window, cx))
                    .child("Remote Servers Only")
                    .child(icon(Lucide::CircleQuestionMark).text_color(color::muted_foreground())),
            )
    }
}
