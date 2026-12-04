//! ≈ `components/dashboard/application/deployments/show-deployments-modal.tsx` +
//! `show-deployments.tsx`, na variante sen accións de build (schedules, backups...).
//!
//! Recibe as filas xa cargadas (`schedule.list` trae `deployments`) en vez de pedir
//! `deployment.allByType`. Pendente para application/compose: limpar cola, kill
//! build, rollbacks e webhook.

use std::collections::HashSet;

use dokploy_api::routers::deployment;
use dokploy_api::schema::schedule::ScheduleDeployment;
use gpui_kit::component::WindowExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::deployments::show_deployment;
use crate::components::compat_sst::date_tooltip::date_tooltip;
use crate::components::compat_sst::dialog_action;
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::compat_sst::{card, sonner};
use crate::globals::{color, radius};
use crate::utils::api;

/// `formatDuration(seconds)`
pub fn format_duration(seconds: i64) -> String {
    if seconds < 60 {
        format!("{seconds}s")
    } else {
        format!("{}m {}s", seconds / 60, seconds % 60)
    }
}

/// Cor do punto de `StatusTooltip`.
pub fn status_color(status: &str) -> Hsla {
    match status {
        "error" => color::destructive(),
        "done" => color::green_500(),
        "running" => color::yellow_500(),
        "idle" => color::card(),
        _ => color::muted_foreground(),
    }
}

pub struct ShowDeployments {
    kind: &'static str,
    deployments: Vec<ScheduleDeployment>,
    server_id: Option<String>,
    removing: HashSet<String>,
    on_changed: crate::utils::Callback,
}

/// Abre o diálogo "Deployments" (`kind`: "schedule", "backup"...).
pub fn open(
    kind: &'static str,
    deployments: Vec<ScheduleDeployment>,
    server_id: Option<String>,
    on_changed: crate::utils::Callback,
    window: &mut Window,
    cx: &mut App,
) {
    let view = cx.new(|_| ShowDeployments {
        kind,
        deployments,
        server_id,
        removing: HashSet::new(),
        on_changed,
    });
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w((window.viewport_size().width * 0.9).min(px(1024.)))
            .p_0()
            .child(view.clone())
    });
}

impl ShowDeployments {
    fn remove(&mut self, deployment_id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.removing.insert(deployment_id.clone());
        cx.notify();
        let id = deployment_id.clone();
        let request = api::call(cx, move |c| async move { deployment::remove_deployment(&c, &id).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.removing.remove(&deployment_id);
                match result {
                    Ok(()) => {
                        this.deployments.retain(|d| d.deployment_id != deployment_id);
                        sonner::success("Deployment deleted successfully", window, cx);
                        (this.on_changed)(window, cx);
                    }
                    Err(_) => sonner::error("Error deleting deployment", window, cx),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ShowDeployments {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // "See the last 10 deployments": a lista xa vén ordenada da máis nova á máis vella.
        let rows = self.deployments.iter().take(10).enumerate().map(|(index, d)| {
            let status = d.status.clone().unwrap_or_else(|| "idle".into());
            let can_delete = status == "done" || status == "error";
            let duration = d
                .started_at
                .zip(d.finished_at)
                .map(|(start, end)| format_duration((end - start).num_seconds()));
            let (log_path, server_id, error) = (d.log_path.clone(), self.server_id.clone(), d.error_message.clone());
            let id = d.deployment_id.clone();
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .p_4()
                .rounded(radius::lg())
                .border_1()
                .border_color(color::border())
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_4()
                                .font_weight(FontWeight::MEDIUM)
                                .child(format!("{}. {}", index + 1, capitalize(&status)))
                                .child(div().size_2p5().rounded_full().bg(status_color(&status))),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(color::muted_foreground())
                                        .child(d.title.clone().unwrap_or_default().trim().to_string()),
                                )
                                .when_some(d.description.clone().filter(|s| !s.trim().is_empty()), |el, desc| {
                                    el.child(
                                        div()
                                            .text_xs()
                                            .font_family("monospace")
                                            .text_color(color::muted_foreground())
                                            .child(desc),
                                    )
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_end()
                        .gap_2()
                        .max_w(px(300.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_sm()
                                .child(date_tooltip(("deployment-date", index), d.created_at))
                                .when_some(duration, |el, duration| {
                                    el.child(
                                        badge(BadgeVariant::Outline, duration)
                                            .child(icon(Lucide::Clock).size_3()),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    Button::new(("view-deployment", index))
                                        .disabled(log_path.is_none())
                                        .on_click(move |_, window, cx| {
                                            if let Some(path) = log_path.clone() {
                                                show_deployment::open(path, server_id.clone(), error.clone(), window, cx);
                                            }
                                        })
                                        .child("View"),
                                )
                                .when(can_delete, |el| {
                                    let loading = self.removing.contains(&id);
                                    let entity = cx.entity().downgrade();
                                    el.child(
                                        Button::new(("delete-deployment", index))
                                            .variant(Variant::Destructive)
                                            .size(Size::Sm)
                                            .loading(loading)
                                            .on_click(move |_, window, cx| {
                                                let (entity, id) = (entity.clone(), id.clone());
                                                dialog_action::confirm(
                                                    "Delete Deployment",
                                                    "Are you sure you want to delete this deployment? This action cannot be undone.",
                                                    false,
                                                    move |window, cx| {
                                                        entity
                                                            .update(cx, |this, cx| this.remove(id.clone(), window, cx))
                                                            .ok();
                                                    },
                                                    window,
                                                    cx,
                                                );
                                            })
                                            .child("Delete")
                                            .child(crate::components::ui::icon::trash_2()),
                                    )
                                }),
                        ),
                )
        });

        let empty = self.deployments.is_empty();
        div()
            .flex()
            .flex_col()
            .child(
                card::header()
                    .child(card::title("Deployments"))
                    .child(card::description(format!(
                        "See the last 10 deployments for this {}",
                        self.kind
                    ))),
            )
            .child(
                card::content()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .when(empty, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap_3()
                                .pt_10()
                                .min_h(px(200.))
                                .child(icon(Lucide::SquareStack).size_8().text_color(color::muted_foreground()))
                                .child(
                                    div()
                                        .text_base()
                                        .text_color(color::muted_foreground())
                                        .child("No deployments found"),
                                ),
                        )
                    })
                    .children(rows),
            )
    }
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}
