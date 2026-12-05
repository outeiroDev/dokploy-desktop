//! ≈ `settings/web-server/toggle-panel-port.tsx`: "Enable/Disable Port 3000" do menú
//! "Server" (acceso ao panel por `http://<ip>:3000`).

use dokploy_api::routers::settings;
use dokploy_api::schema::settings::PanelPortStatus;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::settings::action_dialog::ActionDialog;
use crate::components::dashboard::settings::use_health_check_after_mutation::{self as health, Options};
use crate::components::dashboard::shared::show_external_credentials::api_message;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::api;

/// `<code className="rounded bg-muted px-1 py-0.5 text-xs">`
fn code(text: impl Into<SharedString>) -> Div {
    div()
        .px_1()
        .py_0p5()
        .rounded(radius::sm())
        .bg(color::muted())
        .text_xs()
        .font_family("monospace")
        .child(text.into())
}

/// Estado de `<TogglePanelPort />`; o menú pinta o elemento con `label()`.
pub struct TogglePanelPort {
    /// `settings.getPanelPortStatus`
    data: Option<PanelPortStatus>,
    /// `isPending || isExecuting`
    pub busy: bool,
}

impl TogglePanelPort {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut this = Self { data: None, busy: false };
        this.refetch(cx);
        this
    }

    fn refetch(&mut self, cx: &mut Context<Self>) {
        let request = api::call(cx, |c| async move { settings::get_panel_port_status(&c).await });
        cx.spawn(async move |this, cx| {
            if let Ok(data) = request.await {
                this.update(cx, |this, cx| {
                    this.data = data;
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn enabled(&self) -> bool {
        self.data.as_ref().is_some_and(|d| d.enabled)
    }

    /// `{data?.enabled ? "Disable" : "Enable"} Port 3000`
    pub fn label(&self) -> &'static str {
        if self.enabled() { "Disable Port 3000" } else { "Enable Port 3000" }
    }

    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let data = self.data.clone().unwrap_or_default();
        let enabled = data.enabled;
        let can_disable = data.panel_host.is_some() && data.accessed_via_panel_host;
        let blocked = enabled && !can_disable;
        let this = cx.entity().downgrade();
        ActionDialog::new(self.label())
            .destructive(enabled)
            .disabled(blocked || self.busy)
            .open(
                move || description(&data),
                move |_, cx| {
                    this.update(cx, |this, cx| this.toggle(!enabled, cx)).ok();
                },
                window,
                cx,
            );
    }

    fn toggle(&mut self, enable: bool, cx: &mut Context<Self>) {
        self.busy = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { settings::toggle_panel_port(&c, enable).await });
        // `successMessage: data?.enabled ? "Port 3000 disabled" : "Port 3000 enabled"`
        let message = if enable { "Port 3000 enabled" } else { "Port 3000 disabled" };
        cx.spawn(async move |this, cx| {
            let options = Options::new(message).poll_interval(3000);
            let result = health::execute(cx, request, options).await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(()) => this.refetch(cx),
                    Err(err) => {
                        sonner::error(api_message(&err).unwrap_or_else(|| "Failed to update port 3000".into()), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

fn description(data: &PanelPortStatus) -> AnyElement {
    let host = data.panel_host.clone();
    let body = if data.enabled {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child("The panel will stop being reachable at")
                    .child(code("http://<server-ip>:3000"))
                    .child("and will only be available through")
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child(format!("{}.", host.clone().unwrap_or_else(|| "your domain".into()))),
                    ),
            )
            .when(host.is_none(), |el| {
                el.child(alert_block(AlertType::Error, "Configure a domain for the panel first."))
            })
            .when_some(host.clone().filter(|_| !data.accessed_via_panel_host), |el, host| {
                el.child(alert_block(
                    AlertType::Error,
                    format!("You must be accessing the panel through {host} to disable port 3000."),
                ))
            })
    } else {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .child("The panel will be reachable again at")
            .child(code("http://<server-ip>:3000"))
            .child(".")
    };
    let recovery = data.recovery_command.clone();
    div()
        .flex()
        .flex_col()
        .gap_4()
        .child(body)
        .child(alert_block(AlertType::Warning, "The Dokploy service will restart, which takes a few seconds."))
        .when(data.enabled, |el| {
            el.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_sm().child("If you lose access, run this on the server to re-enable the port:"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .p_2()
                            .rounded(radius::md())
                            .bg(color::muted())
                            .child(div().flex_1().min_w_0().text_xs().font_family("monospace").child(recovery.clone()))
                            .child(
                                Button::new("copy-recovery-command")
                                    .variant(Variant::Ghost)
                                    .size(Size::Icon)
                                    .on_click(move |_, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(recovery.clone()));
                                        sonner::success("Command copied to clipboard", None, cx);
                                    })
                                    .child(icon(Lucide::Copy)),
                            ),
                    ),
            )
        })
        .into_any_element()
}
