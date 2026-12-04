//! `/dashboard/sandboxes/$sandboxId` · `apps/dokploy/src/routes/dashboard/sandboxes/$sandboxId.tsx`

use std::rc::Rc;
use std::time::Duration;

use dokploy_api::routers::sandbox;
use dokploy_api::schema::Sandbox;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::sandbox::extend_sandbox_timeout;
use crate::components::dashboard::sandbox::sandbox_console::SandboxConsole;
use crate::components::dashboard::sandbox::sandbox_status_badge::sandbox_status_badge;
use crate::components::dashboard::sandbox::show_sandboxes::format_expires_in;
use crate::components::compat_sst::date_tooltip::date_tooltip;
use crate::components::compat_sst::dialog_action;
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::compat_sst::{card, sonner};
use crate::globals::color;
use crate::router::{self, Route};
use crate::utils::{api, session};

pub fn page(sandbox_id: &str, window: &mut Window, cx: &mut App) -> AnyView {
    let id = sandbox_id.to_string();
    cx.new(|cx| SandboxPage::new(id, window, cx)).into()
}

struct SandboxPage {
    sandbox_id: String,
    data: Option<Sandbox>,
    killing: bool,
    console: Entity<SandboxConsole>,
    _poll: Task<()>,
    _session: Subscription,
}

impl SandboxPage {
    fn new(sandbox_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let id = sandbox_id.clone();
        let console = cx.new(|cx| SandboxConsole::new(id.clone(), window, cx));
        // `refetchInterval: 10_000`
        let poll = cx.spawn(async move |this, cx| {
            loop {
                if this.update(cx, |this, cx| this.refetch(cx)).is_err() {
                    break;
                }
                cx.background_executor().timer(Duration::from_secs(10)).await;
            }
        });
        Self {
            sandbox_id,
            data: None,
            killing: false,
            console,
            _poll: poll,
            _session: cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
        }
    }

    fn refetch(&mut self, cx: &mut Context<Self>) {
        let id = self.sandbox_id.clone();
        let request = api::call(cx, move |c| async move { sandbox::one(&c, &id).await });
        cx.spawn(async move |this, cx| {
            if let Ok(data) = request.await {
                this.update(cx, |this, cx| {
                    let running = data.status == "running";
                    let workdir = data.workdir.clone();
                    this.console.update(cx, |console, cx| console.set_state(running, workdir, cx));
                    this.data = Some(data);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn kill(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.killing = true;
        cx.notify();
        let id = self.sandbox_id.clone();
        let request = api::call(cx, move |c| async move { sandbox::kill(&c, &id).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.killing = false;
                match result {
                    Ok(()) => {
                        sonner::success("Sandbox killed", window, cx);
                        this.refetch(cx);
                    }
                    Err(_) => sonner::error("Error killing the sandbox", window, cx),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn remove(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.sandbox_id.clone();
        let request = api::call(cx, move |c| async move { sandbox::remove(&c, &id).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |_, window, cx| match result {
                Ok(()) => {
                    sonner::success("Sandbox deleted", window, cx);
                    router::navigate(Route::Sandboxes, window, cx);
                }
                Err(_) => sonner::error("Error deleting the sandbox", window, cx),
            })
            .ok();
        })
        .detach();
    }
}

/// `Field`: etiqueta en maiúsculas e valor.
fn field(label: &str, value: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .min_w_0()
        .child(div().text_xs().text_color(color::muted_foreground()).child(label.to_uppercase()))
        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(value))
}

impl Render for SandboxPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let permissions = session::session(cx).read(cx).permissions.clone();
        let (can_create, can_delete) = (permissions.can("sandbox", "create"), permissions.can("sandbox", "delete"));
        let data = self.data.clone();
        let running = data.as_ref().is_some_and(|d| d.status == "running");
        let this = cx.entity().downgrade();
        let dash = || "—".to_string();

        let header = card::header()
            .flex_row()
            .flex_wrap()
            .justify_between()
            .items_start()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(card::title(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(icon(Lucide::Box).size_6().text_color(color::muted_foreground()))
                            .child(data.as_ref().map(|d| d.name.clone()).unwrap_or_default())
                            .when_some(data.as_ref(), |el, d| el.child(sandbox_status_badge(&d.status))),
                    ))
                    .child(
                        div()
                            .text_sm()
                            .font_family("monospace")
                            .text_color(color::muted_foreground())
                            .child(self.sandbox_id.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap_2()
                    .child(badge(
                        BadgeVariant::Default,
                        data.as_ref()
                            .and_then(|d| d.server.as_ref().map(|s| s.name.clone()))
                            .unwrap_or_else(|| "Dokploy Server".into()),
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new("back-to-sandboxes")
                                    .variant(Variant::Outline)
                                    .on_click(|_, window, cx| router::navigate(Route::Sandboxes, window, cx))
                                    .child(icon(Lucide::ArrowLeft))
                                    .child("Sandboxes"),
                            )
                            .when(running && can_create, |el| {
                                let on_saved: crate::utils::Callback = {
                                    let this = this.clone();
                                    Rc::new(move |_, cx| {
                                        this.update(cx, |this, cx| this.refetch(cx)).ok();
                                    })
                                };
                                let timeout = data.as_ref().map_or(300_000, |d| d.timeout_ms);
                                el.child(extend_sandbox_timeout::button(self.sandbox_id.clone(), timeout, on_saved))
                                    .child({
                                        let this = this.clone();
                                        Button::new("kill-sandbox")
                                            .variant(Variant::Destructive)
                                            .loading(self.killing)
                                            .on_click(move |_, window, cx| {
                                                let this = this.clone();
                                                dialog_action::confirm(
                                                    "Kill sandbox",
                                                    "The container will be stopped and removed. Files inside it are lost.",
                                                    false,
                                                    move |window, cx| {
                                                        this.update(cx, |this, cx| this.kill(window, cx)).ok();
                                                    },
                                                    window,
                                                    cx,
                                                );
                                            })
                                            .child(icon(Lucide::Skull))
                                            .child("Kill")
                                    })
                            })
                            .when(can_delete, |el| {
                                let this = this.clone();
                                el.child(
                                    Button::new("delete-sandbox")
                                        .variant(Variant::Ghost)
                                        .size(Size::Icon)
                                        .on_click(move |_, window, cx| {
                                            let this = this.clone();
                                            dialog_action::confirm(
                                                "Delete sandbox",
                                                "Removes the sandbox record (and its container if still running).",
                                                false,
                                                move |window, cx| {
                                                    this.update(cx, |this, cx| this.remove(window, cx)).ok();
                                                },
                                                window,
                                                cx,
                                            );
                                        })
                                        .child(crate::components::ui::icon::trash_2().text_color(color::destructive())),
                                )
                            }),
                    ),
            );

        let d = data.as_ref();
        let fields = vec![
            field("Image", d.map(|d| d.image.clone()).unwrap_or_default()),
            field("Template", d.and_then(|d| d.template.clone()).unwrap_or_else(|| "custom".into())),
            field("CPU", d.map(|d| format!("{} vCPU", d.cpu)).unwrap_or_default()),
            field("Memory", d.map(|d| format!("{} MB", d.memory_mb)).unwrap_or_default()),
            field("PIDs limit", d.map(|d| d.pids_limit.to_string()).unwrap_or_default()),
            field("Network", d.map(|d| d.network_mode.clone()).unwrap_or_default()),
            field("Runtime", d.and_then(|d| d.runtime.clone()).unwrap_or_else(|| "default".into())),
            field("Workdir", d.map(|d| d.workdir.clone()).unwrap_or_default()),
            field("User", d.and_then(|d| d.user.clone()).unwrap_or_else(|| "image default".into())),
            field(
                "Timeout",
                format!("{} min", (d.map_or(0, |d| d.timeout_ms) as f64 / 60_000.).round() as i64),
            ),
            field("Expires", d.map(|d| format_expires_in(d.expires_at, &d.status)).unwrap_or_else(dash)),
            field(
                "Hard limit",
                match d.and_then(|d| d.deadline_at) {
                    Some(at) => date_tooltip("sandbox-deadline", at).into_any_element(),
                    None => dash().into_any_element(),
                },
            ),
            field(
                "Created",
                match d {
                    Some(d) => date_tooltip("sandbox-created", d.created_at).into_any_element(),
                    None => dash().into_any_element(),
                },
            ),
            field(
                "Container",
                div().font_family("monospace").text_xs().child(
                    d.and_then(|d| d.container_id.clone())
                        .map(|c| c.chars().take(12).collect::<String>())
                        .unwrap_or_else(dash),
                ),
            ),
        ];
        // `grid grid-cols-2 md:grid-cols-4 gap-6`
        let cols = if f32::from(window.viewport_size().width) >= 768. { 4 } else { 2 };
        let mut rows = Vec::new();
        let mut fields = fields.into_iter().peekable();
        while fields.peek().is_some() {
            let mut row: Vec<Div> = fields.by_ref().take(cols).map(|f| div().flex_1().min_w_0().child(f)).collect();
            while row.len() < cols {
                row.push(div().flex_1());
            }
            rows.push(div().flex().gap_6().children(row));
        }

        div().pb_10().child(card::page(
            div().flex().flex_col().child(header).child(
                div()
                    .flex()
                    .flex_col()
                    .gap_6()
                    .py_8()
                    .px_6()
                    .border_t_1()
                    .border_color(color::border())
                    .child(
                        card::card()
                            .bg(color::background())
                            .child(card::header().child(card::title("Details")))
                            .child(card::content().flex().flex_col().gap_6().children(rows)),
                    )
                    .when(can_create, |el| el.child(self.console.clone())),
            ),
        ))
    }
}
