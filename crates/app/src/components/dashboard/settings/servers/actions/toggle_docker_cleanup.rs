//! ≈ `servers/actions/toggle-docker-cleanup.tsx`: interruptor "Daily Docker Cleanup".

use dokploy_api::routers::{server, settings};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;

use crate::components::dashboard::settings::web_server_settings::{self, WebServerSettingsQuery};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::components::ui::switch::switch;
use crate::globals::color;
use crate::utils::api;

const TOOLTIP: &str = "Runs a full Docker cleanup daily, pruning stopped containers, unused images, build cache, and system resources. This may remove images built for Compose services that run on-demand (backup runners, cron jobs, one-off tasks).\n\nFor custom cleanup strategies, use Schedule Jobs on your web server or remote servers.";

pub struct ToggleDockerCleanup {
    server_id: Option<String>,
    /// `getWebServerSettings` (sen `serverId`).
    web_server: Entity<WebServerSettingsQuery>,
    /// `server.one(...).enableDockerCleanup` (con `serverId`).
    server_enabled: Option<bool>,
    _sub: Subscription,
}

impl ToggleDockerCleanup {
    pub fn new(server_id: Option<String>, cx: &mut Context<Self>) -> Self {
        let web_server = web_server_settings::get(cx);
        let sub = cx.observe(&web_server, |_, _, cx| cx.notify());
        let mut this = Self {
            server_id,
            web_server,
            server_enabled: None,
            _sub: sub,
        };
        this.refetch_server(cx);
        this
    }

    fn refetch_server(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.server_id.clone() else { return };
        let request = api::call(cx, move |c| async move { server::enable_docker_cleanup(&c, &id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                if let Ok(enabled) = result {
                    this.server_enabled = Some(enabled);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn enabled(&self, cx: &App) -> bool {
        match self.server_id {
            Some(_) => self.server_enabled.unwrap_or(false),
            None => self.web_server.read(cx).data.as_ref().is_some_and(|d| d.enable_docker_cleanup),
        }
    }

    fn toggle(&mut self, checked: bool, cx: &mut Context<Self>) {
        let server_id = self.server_id.clone();
        let request = api::call(cx, move |c| async move {
            settings::update_docker_cleanup(&c, checked, server_id.as_deref()).await
        });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| match result {
                Ok(()) => {
                    if this.server_id.is_some() {
                        this.refetch_server(cx);
                    } else {
                        web_server_settings::refetch(cx);
                    }
                    sonner::success("Docker Cleanup updated", None, cx);
                }
                Err(_) => {
                    sonner::error("Docker Cleanup Error", cx);
                }
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ToggleDockerCleanup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let enabled = self.enabled(cx);
        div()
            .flex()
            .items_center()
            .gap_4()
            .child(switch(
                "docker-cleanup",
                enabled,
                false,
                cx.listener(move |this, _, _, cx| this.toggle(!enabled, cx)),
            ))
            .child(
                div()
                    .id("docker-cleanup-label")
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(color::primary())
                    .cursor_pointer()
                    .tooltip(|window, cx| Tooltip::new(TOOLTIP).build(window, cx))
                    .child("Daily Docker Cleanup")
                    .child(icon(Lucide::CircleQuestionMark).text_color(color::muted_foreground())),
            )
    }
}
