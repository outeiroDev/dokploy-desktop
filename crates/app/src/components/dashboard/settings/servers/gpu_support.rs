//! ≈ `settings/servers/gpu-support.tsx`: tarxeta "GPU Configuration" (estado da GPU e
//! activación do soporte en Docker Swarm).

use dokploy_api::routers::settings;
use dokploy_api::schema::settings::GpuStatus;
use gpui_kit::*;

use crate::components::dashboard::application::advanced::form::spinner;
use crate::components::dashboard::shared::show_external_credentials::api_message;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Size};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::utils::api;

pub struct GpuSupport {
    /// `""` = o servidor de Dokploy (como `<GPUSupport serverId="" />`).
    server_id: String,
    status: Option<GpuStatus>,
    /// `isChecking || isRefreshing`
    checking: bool,
    /// `isLoading` (setup en curso)
    loading: bool,
}

impl GpuSupport {
    pub fn new(server_id: String, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            server_id,
            status: None,
            checking: false,
            loading: false,
        };
        this.refresh(cx);
        this
    }

    /// `handleRefresh`
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.checking = true;
        cx.notify();
        let server_id = self.server_id.clone();
        let request = api::call(cx, move |c| async move { settings::check_gpu_status(&c, Some(&server_id)).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.checking = false;
                match result {
                    Ok(status) => this.status = Some(status),
                    Err(_) => {
                        sonner::error("Failed to refresh GPU status", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `handleEnableGPU`
    fn enable(&mut self, cx: &mut Context<Self>) {
        self.loading = true;
        cx.notify();
        let server_id = self.server_id.clone();
        let request = api::call(cx, move |c| async move { settings::setup_gpu(&c, Some(&server_id)).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.loading = false;
                match result {
                    Ok(()) => {
                        sonner::success("GPU support enabled successfully", None, cx);
                        this.refresh(cx);
                    }
                    Err(err) => {
                        sonner::error(
                            api_message(&err)
                                .unwrap_or_else(|| "Failed to enable GPU support. Please check server logs.".into()),
                            cx,
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// `<StatusRow label isEnabled description />` (tamén a usa `ValidateServer`).
pub fn status_row(label: &'static str, enabled: bool, description: String) -> Div {
    let tint = if enabled { color::green_500() } else { color::red_500() };
    div()
        .flex()
        .items_center()
        .justify_between()
        .child(div().text_sm().child(label))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().text_sm().text_color(tint).child(description))
                .child(icon(if enabled { Lucide::CircleCheck } else { Lucide::CircleX }).text_color(tint)),
        )
}

/// `<StatusRow label value showIcon={false} />`
fn value_row(label: &'static str, value: String) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .child(div().text_sm().child(label))
        .child(div().text_sm().text_color(color::muted_foreground()).child(value))
}

/// Bloque `border rounded-lg p-4` con título e descrición (tamén en `ValidateServer`).
pub fn section(title: &'static str, description: &'static str, rows: Vec<Div>) -> Div {
    div()
        .flex()
        .flex_col()
        .p_4()
        .rounded(radius::lg())
        .border_1()
        .border_color(color::border())
        .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).mb_1().child(title))
        .child(div().text_sm().text_color(color::muted_foreground()).mb_4().child(description))
        .child(div().flex().flex_col().gap_2p5().children(rows))
}

impl Render for GpuSupport {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.status.clone().unwrap_or_default();
        let enable_label = if self.loading {
            "Loading..."
        } else if s.swarm_enabled {
            "Reconfigure GPU"
        } else {
            "Enable GPU"
        };
        let this = cx.entity().downgrade();

        let header = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_end()
            .justify_between()
            .gap_2()
            .p_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(icon(Lucide::Cpu).size_5())
                            .child(div().text_xl().font_weight(FontWeight::MEDIUM).child("GPU Configuration")),
                    )
                    .child(card::description("Configure and monitor GPU support")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("enable-gpu")
                            .loading(self.loading)
                            .disabled(self.loading || self.checking)
                            .on_click(move |_, window, cx| {
                                let this = this.clone();
                                dialog_action::confirm(
                                    window,
                                    cx,
                                    "Enable GPU Support?",
                                    "This will enable GPU support for Docker Swarm on this server. Make sure you have the required hardware and drivers installed.",
                                    move |_, cx| {
                                        this.update(cx, |this, cx| this.enable(cx)).ok();
                                    },
                                );
                            })
                            .child(enable_label),
                    )
                    .child(
                        Button::new("refresh-gpu")
                            .size(Size::Icon)
                            .disabled(self.checking)
                            .on_click(cx.listener(|this, _, _, cx| this.refresh(cx)))
                            .child(if self.checking {
                                spinner(px(20.)).into_any_element()
                            } else {
                                icon(Lucide::RefreshCw).size_5().into_any_element()
                            }),
                    ),
            );

        let requirements = alert_block(
            AlertType::Info,
            div()
                .flex()
                .flex_col()
                .child(div().font_weight(FontWeight::MEDIUM).mb_2().child("System Requirements:"))
                .child(
                    div().flex().flex_col().gap_1().text_sm().children(
                        [
                            "NVIDIA GPU hardware must be physically installed",
                            "NVIDIA drivers must be installed and running (check with nvidia-smi)",
                            "NVIDIA Container Runtime must be installed (nvidia-container-runtime)",
                            "User must have sudo/administrative privileges",
                            "System must support CUDA for GPU acceleration",
                        ]
                        .map(|l| div().child(format!("• {l}"))),
                    ),
                ),
        );

        let details = if self.checking && self.status.is_none() {
            div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .py_4()
                .text_color(color::muted_foreground())
                .child(spinner(px(16.)))
                .child("Checking GPU status...")
        } else {
            let gpus = s.gpu_resources;
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(section(
                    "Prerequisites",
                    "Shows all software checks and available hardware",
                    vec![
                        status_row(
                            "NVIDIA Driver",
                            s.driver_installed,
                            s.driver_version
                                .clone()
                                .map_or_else(|| "Not Installed".into(), |v| format!("Installed (v{v})")),
                        ),
                        value_row("GPU Model", s.gpu_model.clone().unwrap_or_else(|| "Not Detected".into())),
                        value_row("GPU Memory", s.memory_info.clone().unwrap_or_else(|| "Not Available".into())),
                        value_row("Available GPUs", s.available_gpus.to_string()),
                        status_row(
                            "CUDA Support",
                            s.cuda_support,
                            s.cuda_version
                                .clone()
                                .map_or_else(|| "Not Available".into(), |v| format!("Available (v{v})")),
                        ),
                        status_row(
                            "NVIDIA Container Runtime",
                            s.runtime_installed,
                            if s.runtime_installed { "Installed" } else { "Not Installed" }.into(),
                        ),
                    ],
                ))
                .child(section(
                    "Docker Swarm GPU Status",
                    "Shows the configuration state that changes with the Enable GPU",
                    vec![
                        status_row(
                            "Runtime Configuration",
                            s.runtime_configured,
                            if s.runtime_configured { "Default Runtime" } else { "Not Default Runtime" }.into(),
                        ),
                        status_row(
                            "Swarm GPU Support",
                            s.swarm_enabled,
                            if s.swarm_enabled {
                                format!("Enabled ({gpus} GPU{})", if gpus == 1 { "" } else { "s" })
                            } else {
                                "Not Enabled".into()
                            },
                        ),
                    ],
                ))
        };

        card::card()
            .bg(color::background())
            .child(header)
            .child(card::card_content().flex().flex_col().gap_4().child(requirements).child(details))
    }
}
