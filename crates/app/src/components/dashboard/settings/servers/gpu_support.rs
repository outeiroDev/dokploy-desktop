//! ≈ `components/dashboard/settings/servers/gpu-support.tsx`: estado da GPU (NVIDIA) e
//! o botón para activar o soporte en Docker Swarm. `server_id = None`: o servidor de Dokploy.

use dokploy_api::routers::settings;
use dokploy_api::schema::server::GpuStatus;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::ui::{self, fetch, status_row, value_row};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Size};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::color;

pub struct GpuSupport {
    server_id: Option<String>,
    status: Option<GpuStatus>,
    /// `isLoading` da query.
    checking: bool,
    refreshing: bool,
    /// `setupGPU` en curso.
    loading: bool,
}

impl GpuSupport {
    pub fn new(server_id: Option<String>, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            server_id: server_id.filter(|s| !s.is_empty()),
            status: None,
            checking: true,
            refreshing: false,
            loading: false,
        };
        this.refresh(cx);
        this
    }

    /// `handleRefresh`
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.refreshing = true;
        let id = self.server_id.clone();
        fetch(cx, move |c| async move { settings::check_gpu_status(&c, id.as_deref()).await }, |this: &mut Self, r, cx| {
            this.checking = false;
            this.refreshing = false;
            match r {
                Ok(s) => this.status = Some(s),
                Err(_) => {
                    sonner::error("Failed to refresh GPU status", cx);
                }
            }
        });
    }

    /// `handleEnableGPU`
    fn enable(&mut self, cx: &mut Context<Self>) {
        self.loading = true;
        let id = self.server_id.clone();
        fetch(cx, move |c| async move { settings::setup_gpu(&c, id.as_deref()).await }, |this: &mut Self, r, cx| {
            this.loading = false;
            match r {
                Ok(()) => {
                    sonner::success("GPU support enabled successfully", None, cx);
                    this.refresh(cx);
                }
                Err(err) => {
                    let msg = ui::message(&err);
                    sonner::error(
                        if msg.is_empty() {
                            "Failed to enable GPU support. Please check server logs.".into()
                        } else {
                            msg
                        },
                        cx,
                    );
                }
            }
        });
        cx.notify();
    }
}

fn requirement(text: &'static str) -> Div {
    div().flex().gap_2().child("•").child(text)
}

impl Render for GpuSupport {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let status = self.status.clone().unwrap_or_default();
        let busy = self.checking || self.refreshing;
        let this = cx.entity().downgrade();
        let enable_label = if self.loading {
            "Loading..."
        } else if status.swarm_enabled {
            "Reconfigure GPU"
        } else {
            "Enable GPU"
        };

        let body = if self.checking {
            div()
                .flex()
                .items_center()
                .justify_center()
                .py_4()
                .text_color(color::muted_foreground())
                .child(div().mr_2().child(ui::spinner("gpu-checking")))
                .child("Checking GPU status...")
        } else {
            let gpus = status.gpu_resources;
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(ui::status_block(
                    "Prerequisites",
                    "Shows all software checks and available hardware",
                    vec![
                        status_row(
                            "NVIDIA Driver",
                            status.driver_installed,
                            Some(match &status.driver_version {
                                Some(v) => format!("Installed (v{v})"),
                                None => "Not Installed".into(),
                            }),
                        ),
                        value_row("GPU Model", status.gpu_model.clone().unwrap_or_else(|| "Not Detected".into())),
                        value_row("GPU Memory", status.memory_info.clone().unwrap_or_else(|| "Not Available".into())),
                        value_row("Available GPUs", status.available_gpus.to_string()),
                        status_row(
                            "CUDA Support",
                            status.cuda_support.unwrap_or(false),
                            Some(match &status.cuda_version {
                                Some(v) => format!("Available (v{v})"),
                                None => "Not Available".into(),
                            }),
                        ),
                        status_row(
                            "NVIDIA Container Runtime",
                            status.runtime_installed,
                            Some(if status.runtime_installed { "Installed" } else { "Not Installed" }.into()),
                        ),
                    ],
                ))
                .child(ui::status_block(
                    "Docker Swarm GPU Status",
                    "Shows the configuration state that changes with the Enable GPU",
                    vec![
                        status_row(
                            "Runtime Configuration",
                            status.runtime_configured,
                            Some(if status.runtime_configured { "Default Runtime" } else { "Not Default Runtime" }.into()),
                        ),
                        status_row(
                            "Swarm GPU Support",
                            status.swarm_enabled,
                            Some(if status.swarm_enabled {
                                format!("Enabled ({gpus} GPU{})", if gpus != 1 { "s" } else { "" })
                            } else {
                                "Not Enabled".into()
                            }),
                        ),
                    ],
                ))
        };

        card::card()
            .bg(color::background())
            .child(
                card::card_header().child(
                    div()
                        .flex()
                        .justify_between()
                        .items_end()
                        .gap_2()
                        .w_full()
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
                                        .disabled(busy)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.refresh(cx);
                                            cx.notify();
                                        }))
                                        .when(busy, |b| b.child(ui::spin("gpu-refresh", icon(Lucide::LoaderCircle).size_5())))
                                        .when(!busy, |b| b.child(icon(Lucide::RefreshCw).size_5())),
                                ),
                        ),
                ),
            )
            .child(
                card::card_content()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(alert_block(
                        AlertType::Info,
                        div()
                            .flex()
                            .flex_col()
                            .child(div().font_weight(FontWeight::MEDIUM).mb_2().child("System Requirements:"))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .text_sm()
                                    .child(requirement("NVIDIA GPU hardware must be physically installed"))
                                    .child(requirement(
                                        "NVIDIA drivers must be installed and running (check with nvidia-smi)",
                                    ))
                                    .child(requirement(
                                        "NVIDIA Container Runtime must be installed (nvidia-container-runtime)",
                                    ))
                                    .child(requirement("User must have sudo/administrative privileges"))
                                    .child(requirement("System must support CUDA for GPU acceleration")),
                            ),
                    ))
                    .child(body),
            )
    }
}
