//! ≈ `components/dashboard/sandbox/show-sandboxes.tsx`: táboa de sandboxes do servidor,
//! refrescada cada 10 s.

use std::time::Duration;

use chrono::{DateTime, Utc};
use dokploy_api::routers::sandbox;
use dokploy_api::schema::Sandbox;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::sandbox_status_badge::sandbox_status_badge;
use crate::components::shared::date_tooltip::date_tooltip;
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{sonner, table};
use crate::globals::{color, radius};
use crate::router::{self, Route};
use crate::utils::date::format_distance_to_now;
use crate::utils::{api, session};

/// `formatExpiresIn(expiresAt, status)`
pub fn format_expires_in(expires_at: Option<DateTime<Utc>>, status: &str) -> String {
    match expires_at {
        Some(at) if status == "running" => {
            if at <= Utc::now() {
                "expired".into()
            } else {
                format_distance_to_now(at)
            }
        }
        _ => "—".into(),
    }
}

/// Lista de sandboxes dun servidor (`None` = servidor de Dokploy).
pub async fn fetch(c: std::sync::Arc<dokploy_api::Client>, server_id: Option<String>) -> dokploy_api::Result<Vec<Sandbox>> {
    let list = sandbox::list(&c, server_id.as_deref()).await?;
    // Sen `serverId` a API devolve todos: quedámonos cos locais (o `null` de Dokploy).
    Ok(match server_id {
        Some(_) => list,
        None => list.into_iter().filter(|s| s.server_id.is_none()).collect(),
    })
}

pub struct ShowSandboxes {
    server_id: Option<String>,
    sandboxes: Option<Vec<Sandbox>>,
    _poll: Task<()>,
}

impl ShowSandboxes {
    pub fn new(server_id: Option<String>, cx: &mut Context<Self>) -> Self {
        let id = server_id.clone();
        // `refetchInterval: 10_000`
        let poll = cx.spawn(async move |this, cx| {
            loop {
                let request = this.update(cx, |_, cx| {
                    let id = id.clone();
                    api::call(cx, move |c| fetch(c, id))
                });
                let Ok(request) = request else { break };
                let result = request.await;
                if this
                    .update(cx, |this, cx| {
                        if let Ok(list) = result {
                            this.sandboxes = Some(list);
                        } else if this.sandboxes.is_none() {
                            this.sandboxes = Some(Vec::new());
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
                cx.background_executor().timer(Duration::from_secs(10)).await;
            }
        });
        Self {
            server_id,
            sandboxes: None,
            _poll: poll,
        }
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        let id = self.server_id.clone();
        let request = api::call(cx, move |c| fetch(c, id));
        cx.spawn(async move |this, cx| {
            if let Ok(list) = request.await {
                this.update(cx, |this, cx| {
                    this.sandboxes = Some(list);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn kill(&mut self, sandbox_id: String, window: &mut Window, cx: &mut Context<Self>) {
        let request = api::call(cx, move |c| async move { sandbox::kill(&c, &sandbox_id).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, _, cx| match result {
                Ok(()) => {
                    sonner::success("Sandbox killed", None, cx);
                    this.reload(cx);
                }
                Err(_) => {
                    sonner::error("Error killing the sandbox", cx);
                }
            })
            .ok();
        })
        .detach();
    }
}

/// Anchos das columnas (Name, Image, Status, CPU / RAM, Expires, Created, Actions).
const COLUMNS: [f32; 7] = [1.4, 1.6, 0.9, 1.1, 1.0, 1.0, 0.7];

fn col(ix: usize, content: Div) -> Div {
    let total: f32 = COLUMNS.iter().sum();
    content.w(relative(COLUMNS[ix] / total)).min_w_0()
}

impl Render for ShowSandboxes {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let min_h = window.viewport_size().height * 0.4;
        let Some(sandboxes) = &self.sandboxes else {
            return div()
                .flex()
                .min_h(min_h)
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(color::muted_foreground())
                .child("Loading...")
                .into_any_element();
        };
        if sandboxes.is_empty() {
            return div()
                .flex()
                .flex_col()
                .w_full()
                .min_h(min_h)
                .items_center()
                .justify_center()
                .gap_2()
                .child(icon(Lucide::Box).size_8().text_color(color::muted_foreground()))
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color::muted_foreground())
                        .child("No sandboxes on this server yet. Create one from the UI or through the API."),
                )
                .into_any_element();
        }

        let can_kill = session::session(cx).read(cx).permissions.can("sandbox", "create");
        let this = cx.entity().downgrade();
        let header = ["Name", "Image", "Status", "CPU / RAM", "Expires", "Created", "Actions"];

        div()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .overflow_hidden()
            .text_sm()
            .child(
                div()
                    .flex()
                    .w_full()
                    .border_b_1()
                    .border_color(color::border())
                    .children(header.iter().enumerate().map(|(ix, h)| {
                        let head = table::head().child(*h);
                        col(ix, if ix == 6 { head.justify_end() } else { head })
                    })),
            )
            .children(sandboxes.iter().enumerate().map(|(i, s)| {
                let route = Route::Sandbox { sandbox_id: s.sandbox_id.clone() };
                let (id, name) = (s.sandbox_id.clone(), s.name.clone());
                let this = this.clone();
                div()
                    .flex()
                    .w_full()
                    .border_b_1()
                    .border_color(color::border())
                    .hover(|s| s.bg(color::alpha(color::muted(), 0.5)))
                    .when(i + 1 == sandboxes.len(), |el| el.border_b_0())
                    .child(col(
                        0,
                        table::cell().whitespace_nowrap().min_w_0().child(div()
                                .id(("sandbox-link", i))
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .cursor_pointer()
                                .hover(|s| s.underline())
                                .on_click(move |_, window, cx| router::navigate(route.clone(), window, cx))
                                .child(s.name.clone())),
                    ))
                    .child(col(
                        1,
                        table::cell().whitespace_nowrap().min_w_0().child(div().truncate().font_family("monospace").text_xs().child(s.image.clone())),
                    ))
                    .child(col(2, table::cell().whitespace_nowrap().min_w_0().child(sandbox_status_badge(&s.status))))
                    .child(col(3, table::cell().whitespace_nowrap().min_w_0().child(format!("{} vCPU / {} MB", s.cpu, s.memory_mb))))
                    .child(col(
                        4,
                        table::cell().whitespace_nowrap().min_w_0().child(div()
                                .text_color(color::muted_foreground())
                                .child(format_expires_in(s.expires_at, &s.status))),
                    ))
                    .child(col(5, table::cell().whitespace_nowrap().min_w_0().child(date_tooltip(("sandbox-created", i), "", s.created_at))))
                    .child(col(
                        6,
                        table::cell().whitespace_nowrap().min_w_0().child(div().when(s.status == "running" && can_kill, |el| {
                            el.child(
                                Button::new(("sandbox-kill", i))
                                    .variant(Variant::Ghost)
                                    .size(Size::Icon)
                                    .on_click(move |_, window, cx| {
                                        let (this, id) = (this.clone(), id.clone());
                                        dialog_action::confirm(
                                            window,
                                            cx,
                                            "Kill sandbox",
                                            format!("The container for \"{name}\" will be stopped and removed."),
                                            move |window, cx| {
                                                this.update(cx, |this, cx| this.kill(id.clone(), window, cx)).ok();
                                            },
                                        );
                                    })
                                    .child(crate::components::ui::icon::trash_2().text_color(color::destructive())),
                            )
                        }))
                        .justify_end(),
                    ))
            }))
            .into_any_element()
    }
}
