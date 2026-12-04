//! ≈ `components/dashboard/application/deployments/show-deployment.tsx`: logs dun
//! despregue en vivo polo WebSocket `/listen-deployment`.
//!
//! Pendente: `AnalyzeLogs` (IA) e o parseo de timestamps de `parseLogs`.

use dokploy_api::WsMessage;
use dokploy_api::routers::deployment;
use futures::channel::mpsc;
use futures::{SinkExt as _, StreamExt as _};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};
use crate::utils::api;

const EXTRA_LOGS_MARK: &str =
    "===================================EXTRA LOGS============================================";

pub struct ShowDeployment {
    server_id: Option<String>,
    data: String,
    error_message: String,
    show_extra_logs: bool,
    copied: bool,
    scroll: ScrollHandle,
    _stream: Task<()>,
}

/// Abre o diálogo "Deployment" cos logs de `log_path`.
pub fn open(
    log_path: String,
    server_id: Option<String>,
    error_message: Option<String>,
    window: &mut Window,
    cx: &mut App,
) {
    let view = cx.new(|cx| ShowDeployment::new(log_path, server_id, error_message, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w((window.viewport_size().width * 0.9).min(px(1024.)))
            .child(view.clone())
    });
}

impl ShowDeployment {
    fn new(log_path: String, server_id: Option<String>, error_message: Option<String>, cx: &mut Context<Self>) -> Self {
        let (tx, mut rx) = mpsc::unbounded::<String>();
        let server = server_id.clone();
        // Lector en tokio: reenvía cada mensaxe ata que se pecha o diálogo (rx cae).
        let reader = api::call(cx, move |c| async move {
            let mut ws = deployment::listen_socket(&c, &log_path, server.as_deref()).await?;
            let mut tx = tx;
            while let Some(Ok(msg)) = ws.next().await {
                if let WsMessage::Text(text) = msg
                    && tx.send(text.to_string()).await.is_err()
                {
                    break;
                }
            }
            let _ = ws.close(None).await;
            Ok(())
        });
        // A tarefa de tokio segue soa; o `JoinHandle` non fai falla.
        drop(reader);
        let stream = cx.spawn(async move |this, cx| {
            while let Some(chunk) = rx.next().await {
                let alive = this.update(cx, |this, cx| {
                    this.data.push_str(&chunk);
                    this.scroll.scroll_to_bottom();
                    cx.notify();
                });
                if alive.is_err() {
                    break;
                }
            }
        });
        Self {
            server_id,
            data: String::new(),
            error_message: error_message.unwrap_or_default(),
            show_extra_logs: false,
            copied: false,
            scroll: ScrollHandle::new(),
            _stream: stream,
        }
    }

    /// Liñas visibles: en servidores remotos agóchase o bloque de "EXTRA LOGS".
    fn lines(&self) -> Vec<&str> {
        let source = if self.data.is_empty() { &self.error_message } else { &self.data };
        let mut hide = false;
        source
            .lines()
            .filter(|line| !line.trim().is_empty())
            .filter(|line| {
                if self.server_id.is_none() {
                    return true;
                }
                if line.contains(EXTRA_LOGS_MARK) {
                    hide = true;
                    return self.show_extra_logs;
                }
                self.show_extra_logs || !hide
            })
            .collect()
    }
}

impl Render for ShowDeployment {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lines: Vec<String> = self.lines().into_iter().map(str::to_string).collect();
        let count = lines.len();
        let height = (window.viewport_size().height * 0.7).min(px(720.));

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Deployment"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_sm()
                            .text_color(color::muted_foreground())
                            .child("See all the details of this deployment |")
                            .child(badge(BadgeVariant::Blank, format!("{count} lines")))
                            .child(
                                Button::new("copy-logs")
                                    .variant(Variant::Outline)
                                    .size(Size::IconXs)
                                    .disabled(count == 0)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let text = this.lines().join("\n");
                                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                                        this.copied = true;
                                        cx.notify();
                                    }))
                                    .child(icon(if self.copied { Lucide::Check } else { Lucide::Copy }).size_3p5()),
                            )
                            .when(self.server_id.is_some(), |el| {
                                el.child(
                                    Checkbox::new("show-extra-logs")
                                        .label("Show Extra Logs")
                                        .checked(self.show_extra_logs)
                                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                            this.show_extra_logs = *checked;
                                            cx.notify();
                                        })),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .id("deployment-logs")
                    .h(height)
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .rounded(radius::lg())
                    .border_1()
                    .border_color(color::border())
                    .bg(color::background())
                    .p_3()
                    .font_family("monospace")
                    .text_xs()
                    .when(lines.is_empty(), |el| {
                        el.flex()
                            .items_center()
                            .justify_center()
                            .text_color(color::muted_foreground())
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(icon(Lucide::LoaderCircle))
                                    .child("Waiting for logs..."),
                            )
                    })
                    .children(lines.into_iter().map(|line| div().whitespace_normal().child(line))),
            )
    }
}
