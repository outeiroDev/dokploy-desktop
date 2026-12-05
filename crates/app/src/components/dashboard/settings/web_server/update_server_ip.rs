//! ≈ `settings/web-server/update-server-ip.tsx`: diálogo "Update Server IP".

use dokploy_api::routers::{server, settings};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::settings::web_server_settings;
use crate::components::dashboard::shared::form;
use crate::components::dashboard::shared::show_external_credentials::api_message;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::color;
use crate::utils::api;

/// `<UpdateServerIp>`
pub fn open(window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| UpdateServerIp::new(window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(512.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Update Server IP"))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child("Update the IP of the server"),
                    ),
            )
            .child(view.clone())
    });
}

pub struct UpdateServerIp {
    input: Entity<InputState>,
    /// `server.publicIp`
    public_ip: Option<String>,
    pending: bool,
    error: Option<String>,
}

impl UpdateServerIp {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let current = web_server_settings::get(cx).read(cx).data.as_ref().and_then(|d| d.server_ip.clone());
        let input = cx.new(|cx| InputState::new(window, cx).default_value(current.unwrap_or_default()));
        let request = api::call(cx, |c| async move { server::public_ip(&c).await });
        cx.spawn(async move |this, cx| {
            if let Ok(ip) = request.await {
                this.update(cx, |this, _| this.public_ip = Some(ip).filter(|ip| !ip.is_empty())).ok();
            }
        })
        .detach();
        Self {
            input,
            public_ip: None,
            pending: false,
            error: None,
        }
    }

    /// `setCurrentIp`
    fn set_current_ip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ip) = self.public_ip.clone() else { return };
        self.input.update(cx, |s, cx| s.set_value(ip, window, cx));
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ip = form::value(&self.input, cx);
        self.pending = true;
        self.error = None;
        cx.notify();
        let request = api::call(cx, move |c| async move { settings::update_server_ip(&c, &ip).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Server IP Updated", None, cx);
                        web_server_settings::refetch(cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        this.error = Some(api_message(&err).unwrap_or_else(|| format!("{err:#}")));
                        sonner::error("Error updating the IP of the server", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for UpdateServerIp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(form::label("Server IP"))
                    .child(
                        div().flex().gap_2().child(form::input(&self.input)).child(
                            div()
                                .id("set-current-ip")
                                .tooltip(|window, cx| Tooltip::new("Set current public IP").build(window, cx))
                                .child(
                                    Button::new("set-current-ip-button")
                                        .variant(Variant::Secondary)
                                        .on_click(cx.listener(|this, _, window, cx| this.set_current_ip(window, cx)))
                                        .child(icon(Lucide::RefreshCw).text_color(color::muted_foreground())),
                                ),
                        ),
                    ),
            )
            .child(
                div().flex().justify_end().child(
                    Button::new("update-server-ip")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child("Update"),
                ),
            )
    }
}
