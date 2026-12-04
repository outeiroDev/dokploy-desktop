//! ≈ `components/dashboard/application/deployments/show-deployments.tsx`.
//!
//! - `ShowDeployments`: a tarxeta completa (`deployment.allByType` cada segundo, webhook,
//!   limpar/kill/cancelar cola, rollbacks, kill process, build atascado).
//! - `open`: variante en diálogo coas filas xa cargadas (`schedule.list` trae
//!   `deployments`), sen accións de build (schedules, backups...).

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

pub struct StaticDeployments {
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
    let view = cx.new(|_| StaticDeployments {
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

impl StaticDeployments {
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
                    Err(_) => {
                        sonner::error("Error deleting deployment", window, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for StaticDeployments {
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

// --- `ShowDeployments` (tarxeta completa) ---

use std::time::Duration;

use dokploy_api::routers::rollback;
use dokploy_api::schema::ServiceKind;
use dokploy_api::schema::deployment::ServiceDeployment;
use gpui_kit::component::tooltip::Tooltip;

use super::{cancel_queues, clear_deployments, kill_build, refresh_token};
use crate::components::dashboard::application::rollbacks::show_rollback_settings;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::dialog_action as confirm_action;
use crate::components::shared::status_tooltip::status_tooltip;
use crate::components::ui::card as ui_card;
use crate::components::ui::sonner as toast;
use crate::utils::session;

const MAX_DESCRIPTION_LENGTH: usize = 200;

/// `truncateDescription`: corta en 200 caracteres, mellor nun espazo.
pub fn truncate_description(text: &str) -> String {
    if text.chars().count() <= MAX_DESCRIPTION_LENGTH {
        return text.to_string();
    }
    let truncated: String = text.chars().take(MAX_DESCRIPTION_LENGTH).collect();
    match truncated.rfind(' ') {
        Some(space) if space > MAX_DESCRIPTION_LENGTH - 20 => format!("{}...", &truncated[..space]),
        _ => format!("{truncated}..."),
    }
}

pub struct ShowDeployments {
    id: String,
    /// `type`: application, compose, previewDeployment, schedule...
    kind: &'static str,
    refresh_token: Option<String>,
    server_id: Option<String>,
    deployments: Option<Vec<ServiceDeployment>>,
    removing: HashSet<String>,
    expanded: HashSet<String>,
    killing: bool,
    rolling_back: bool,
    cancelling: bool,
    /// Accións da cabeceira en curso (`clear`, `kill`, `cancel`).
    busy: HashSet<&'static str>,
    _poll: Task<()>,
    _session: Subscription,
}

impl ShowDeployments {
    pub fn new(
        id: String,
        kind: &'static str,
        server_id: Option<String>,
        refresh_token: Option<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        // `refetchInterval: 1000`
        let poll_id = id.clone();
        let poll = cx.spawn(async move |this, cx| {
            loop {
                let id = poll_id.clone();
                let Ok(request) = this.update(cx, |_, cx| {
                    api::call(cx, move |c| async move { deployment::all_by_type_core(&c, &id, kind).await })
                }) else {
                    break;
                };
                let result = request.await;
                let alive = this.update(cx, |this, cx| {
                    match result {
                        Ok(list) => this.deployments = Some(list),
                        Err(_) => {
                            this.deployments.get_or_insert_default();
                        }
                    }
                    cx.notify();
                });
                if alive.is_err() {
                    break;
                }
                cx.background_executor().timer(Duration::from_secs(1)).await;
            }
        });
        Self {
            id,
            kind,
            refresh_token,
            server_id: server_id.filter(|s| !s.is_empty()),
            deployments: None,
            removing: HashSet::new(),
            expanded: HashSet::new(),
            killing: false,
            rolling_back: false,
            cancelling: false,
            busy: HashSet::new(),
            _poll: poll,
            _session: cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
        }
    }

    /// O token cambia ao refrescalo (`RefreshToken`).
    pub fn set_refresh_token(&mut self, token: Option<String>, cx: &mut Context<Self>) {
        if self.refresh_token != token {
            self.refresh_token = token;
            cx.notify();
        }
    }

    fn service_kind(&self) -> Option<ServiceKind> {
        match self.kind {
            "application" => Some(ServiceKind::Application),
            "compose" => Some(ServiceKind::Compose),
            _ => None,
        }
    }

    /// Executa unha mutation e mostra o toast de éxito ou o erro.
    fn mutate<F>(&mut self, request: F, ok: &'static str, err: Option<&'static str>, done: fn(&mut Self), cx: &mut Context<Self>)
    where
        F: std::future::Future<Output = anyhow::Result<()>> + 'static,
    {
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                done(this);
                match result {
                    Ok(()) => {
                        toast::success(ok, None, cx);
                    }
                    Err(e) => {
                        toast::error(err.map_or_else(|| format!("{e:#}"), str::to_string), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn remove(&mut self, deployment_id: String, cx: &mut Context<Self>) {
        self.removing.insert(deployment_id.clone());
        cx.notify();
        let id = deployment_id.clone();
        let request = api::call(cx, move |c| async move { deployment::remove_deployment(&c, &id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.removing.remove(&deployment_id);
                match result {
                    Ok(()) => {
                        if let Some(list) = this.deployments.as_mut() {
                            list.retain(|d| d.deployment_id != deployment_id);
                        }
                        toast::success("Deployment deleted successfully", None, cx);
                    }
                    Err(_) => {
                        toast::error("Error deleting deployment", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn kill_process(&mut self, deployment_id: String, cx: &mut Context<Self>) {
        self.killing = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { deployment::kill_process(&c, &deployment_id).await });
        self.mutate(request, "Process killed successfully", Some("Error killing process"), |t| t.killing = false, cx);
    }

    fn rollback(&mut self, rollback_id: String, cx: &mut Context<Self>) {
        self.rolling_back = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { rollback::rollback(&c, &rollback_id).await });
        self.mutate(
            request,
            "Rollback initiated successfully",
            Some("Error initiating rollback"),
            |t| t.rolling_back = false,
            cx,
        );
    }

    fn cancel_deployment(&mut self, cx: &mut Context<Self>) {
        let Some(kind) = self.service_kind() else { return };
        self.cancelling = true;
        cx.notify();
        let id = self.id.clone();
        let request = api::call(cx, move |c| async move { service_mutation(&c, kind, "cancelDeployment", &id).await });
        self.mutate(request, "Deployment cancellation requested", None, |t| t.cancelling = false, cx);
    }

    /// `ClearDeployments`, `KillBuild` e `CancelQueues` (application/compose).
    pub(super) fn header_action(&mut self, action: &'static str, cx: &mut Context<Self>) {
        let Some(kind) = self.service_kind() else { return };
        let (procedure, ok) = match action {
            "clear" => ("clearDeployments", "Old deployments cleared successfully"),
            "kill" => ("killBuild", "Build killed successfully"),
            _ => ("cleanQueues", "Queues are being cleaned"),
        };
        self.busy.insert(action);
        cx.notify();
        let id = self.id.clone();
        let request = api::call(cx, move |c| async move { service_mutation(&c, kind, procedure, &id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.busy.remove(action);
                match result {
                    Ok(()) => {
                        toast::success(ok, None, cx);
                    }
                    Err(e) => {
                        toast::error(format!("{e:#}"), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn is_busy(&self, action: &str) -> bool {
        self.busy.contains(action)
    }

    /// "Build appears to be stuck": o máis recente leva máis de 10 min en `running` (só cloud).
    fn stuck(&self, is_cloud: bool) -> bool {
        is_cloud
            && self.deployments.as_ref().and_then(|l| l.first()).is_some_and(|d| {
                d.status.as_deref() == Some("running")
                    && d.started_at.is_some_and(|s| chrono::Utc::now() - s > chrono::Duration::minutes(10))
            })
    }

    fn row(&self, index: usize, d: &ServiceDeployment, cx: &mut Context<Self>) -> AnyElement {
        let status = d.status.clone().unwrap_or_default();
        let title = d.title.clone().unwrap_or_default().trim().to_string();
        let needs_truncation = title.chars().count() > MAX_DESCRIPTION_LENGTH;
        let expanded = self.expanded.contains(&d.deployment_id);
        let can_delete = status == "done" || status == "error";
        let duration = d
            .started_at
            .zip(d.finished_at)
            .map(|(start, end)| format_duration((end - start).num_seconds()));
        let id = d.deployment_id.clone();
        let entity = cx.entity().downgrade();

        let mut actions: Vec<AnyElement> = Vec::new();
        if d.pid.is_some() && status == "running" {
            let (entity, id) = (entity.clone(), id.clone());
            actions.push(
                Button::new(("kill-process", index))
                    .variant(Variant::Destructive)
                    .size(Size::Sm)
                    .loading(self.killing)
                    .on_click(move |_, window, cx| {
                        let (entity, id) = (entity.clone(), id.clone());
                        confirm_action::confirm(
                            window,
                            cx,
                            "Kill Process",
                            "Are you sure you want to kill the process?",
                            move |_, cx| {
                                entity.update(cx, |this, cx| this.kill_process(id.clone(), cx)).ok();
                            },
                        );
                    })
                    .child("Kill Process")
                    .into_any_element(),
            );
        }
        {
            let (log_path, error) = (d.log_path.clone(), d.error_message.clone());
            let server_id = d.build_server_id.clone().or_else(|| self.server_id.clone());
            actions.push(
                Button::new(("view-deployment", index))
                    .on_click(move |_, window, cx| {
                        if let Some(path) = log_path.clone() {
                            show_deployment::open(path, server_id.clone(), error.clone(), window, cx);
                        }
                    })
                    .child("View")
                    .into_any_element(),
            );
        }
        if can_delete {
            let (entity, id) = (entity.clone(), id.clone());
            actions.push(
                Button::new(("delete-deployment", index))
                    .variant(Variant::Destructive)
                    .size(Size::Sm)
                    .loading(self.removing.contains(&d.deployment_id))
                    .on_click(move |_, window, cx| {
                        let (entity, id) = (entity.clone(), id.clone());
                        confirm_action::confirm(
                            window,
                            cx,
                            "Delete Deployment",
                            "Are you sure you want to delete this deployment? This action cannot be undone.",
                            move |_, cx| {
                                entity.update(cx, |this, cx| this.remove(id.clone(), cx)).ok();
                            },
                        );
                    })
                    .child("Delete")
                    .child(crate::components::ui::icon::trash_2())
                    .into_any_element(),
            );
        }
        if let Some(rb) = d.rollback.clone().filter(|_| status == "done" && self.kind == "application") {
            let entity = entity.clone();
            actions.push(
                Button::new(("rollback", index))
                    .variant(Variant::Secondary)
                    .size(Size::Sm)
                    .loading(self.rolling_back)
                    .on_click(move |_, window, cx| {
                        let (entity, rollback_id) = (entity.clone(), rb.rollback_id.clone());
                        confirm_action::confirm(
                            window,
                            cx,
                            "Rollback to this deployment",
                            "Are you sure you want to rollback to this deployment? Please wait a few seconds while the image is pulled from the registry. Your application should be running shortly.",
                            move |_, cx| {
                                entity.update(cx, |this, cx| this.rollback(rollback_id.clone(), cx)).ok();
                            },
                        );
                    })
                    .child(icon(Lucide::RefreshCcw).text_color(color::primary()))
                    .child("Rollback")
                    .into_any_element(),
            );
        }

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
                            .child(status_tooltip(("deployment-status", index), d.status.as_deref(), px(10.))),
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
                                    .whitespace_normal()
                                    .child(if expanded || !needs_truncation { title.clone() } else { truncate_description(&title) }),
                            )
                            .when(needs_truncation, |el| {
                                let id = id.clone();
                                el.child(
                                    div()
                                        .id(("toggle-description", index))
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .mt_1()
                                        .text_xs()
                                        .text_color(color::muted_foreground())
                                        .hover(|s| s.text_color(color::foreground()))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if !this.expanded.remove(&id) {
                                                this.expanded.insert(id.clone());
                                            }
                                            cx.notify();
                                        }))
                                        .child(icon(if expanded { Lucide::ChevronUp } else { Lucide::ChevronDown }).size_3())
                                        .child(if expanded { "Show less" } else { "Show more" }),
                                )
                            })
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
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .text_sm()
                            .when_some(d.created_at, |el, date| {
                                el.child(crate::components::shared::date_tooltip::date_tooltip(
                                    ("deployment-date", index),
                                    "",
                                    date,
                                ))
                            })
                            .when_some(duration, |el, duration| {
                                el.child(
                                    badge(BadgeVariant::Outline, duration)
                                        .text_size(px(10.))
                                        .child(icon(Lucide::Clock).size_3()),
                                )
                            }),
                    )
                    .child(div().flex().items_center().justify_end().gap_2().children(actions)),
            )
            .into_any_element()
    }
}

/// `<router>.<procedure>({ <id>: id })` para application/compose.
async fn service_mutation(c: &dokploy_api::Client, kind: ServiceKind, procedure: &str, id: &str) -> dokploy_api::Result<()> {
    let mut input = serde_json::Map::new();
    input.insert(kind.id_field().into(), id.into());
    c.mutate::<_, serde_json::Value>(&format!("{}.{procedure}", kind.router()), &input)
        .await
        .map(drop)
}

impl Render for ShowDeployments {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_cloud = session::session(cx).read(cx).is_cloud;
        let is_service = matches!(self.kind, "application" | "compose");
        let webhook = self.refresh_token.clone().filter(|t| !t.is_empty()).map(|token| {
            format!(
                "{}/api/deploy{}/{token}",
                api::base_url(cx),
                if self.kind == "compose" { "/compose" } else { "" }
            )
        });
        let stuck = is_service && self.stuck(is_cloud);
        let rows: Vec<AnyElement> = match self.deployments.clone() {
            None => vec![
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .pt_10()
                    .min_h(px(220.))
                    .child(icon(Lucide::LoaderCircle).size_6().text_color(color::muted_foreground()))
                    .child(div().text_base().text_color(color::muted_foreground()).child("Loading deployments..."))
                    .into_any_element(),
            ],
            Some(list) if list.is_empty() => vec![
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .pt_10()
                    .min_h(px(220.))
                    .child(icon(Lucide::SquareStack).size_8().text_color(color::muted_foreground()))
                    .child(div().text_base().text_color(color::muted_foreground()).child("No deployments found"))
                    .into_any_element(),
            ],
            Some(list) => list.iter().enumerate().map(|(i, d)| self.row(i, d, cx)).collect(),
        };

        let entity = cx.entity();
        let mut header_actions: Vec<AnyElement> = Vec::new();
        if let Some(kind) = self.service_kind() {
            header_actions.push(clear_deployments::button(&entity, cx).into_any_element());
            header_actions.push(kill_build::button(&entity, cx).into_any_element());
            if !is_cloud {
                header_actions.push(cancel_queues::button(&entity, cx).into_any_element());
            }
            if kind == ServiceKind::Application {
                let id = self.id.clone();
                header_actions.push(
                    Button::new("configure-rollbacks")
                        .variant(Variant::Outline)
                        .on_click(move |_, window, cx| show_rollback_settings::open(id.clone(), window, cx))
                        .child("Configure Rollbacks")
                        .child(icon(Lucide::Settings))
                        .into_any_element(),
                );
            }
        }

        ui_card::card()
            .bg(color::background())
            .border_color(transparent_black())
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .p_6()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().text_xl().font_weight(FontWeight::MEDIUM).child("Deployments"))
                            .child(ui_card::description(format!("See the last 10 deployments for this {}", self.kind))),
                    )
                    .child(div().flex().flex_wrap().items_center().gap_2().children(header_actions)),
            )
            .child(
                ui_card::card_content()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .when(stuck, |el| {
                        el.child(alert_block(
                            AlertType::Warning,
                            div()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .child(
                                    div()
                                        .child(div().font_weight(FontWeight::MEDIUM).mb_1().child("Build appears to be stuck"))
                                        .child("Hey! Looks like the build has been running for more than 10 minutes. Would you like to cancel this deployment?"),
                                )
                                .child(
                                    div().child(
                                        Button::new("cancel-stuck")
                                            .variant(Variant::Destructive)
                                            .size(Size::Sm)
                                            .loading(self.cancelling)
                                            .on_click(cx.listener(|this, _, _, cx| this.cancel_deployment(cx)))
                                            .child("Cancel Deployment"),
                                    ),
                                ),
                        ))
                    })
                    .when_some(webhook, |el, url| {
                        let copy = url.clone();
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .text_sm()
                                .child("If you want to re-deploy this application use this URL in the config of your git provider or docker")
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_2()
                                        .child("Webhook URL: ")
                                        .child(
                                            div()
                                                .id("webhook-url")
                                                .cursor_pointer()
                                                .on_click(move |_, _, cx| {
                                                    cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                                                    toast::success("Copied to clipboard.", None, cx);
                                                })
                                                .tooltip(|window, cx| Tooltip::new("Copy webhook URL to clipboard").build(window, cx))
                                                .child(
                                                    badge(BadgeVariant::Outline, url)
                                                        .p_2()
                                                        .mx_1()
                                                        .rounded(radius::md())
                                                        .whitespace_normal()
                                                        .child(icon(Lucide::Copy).ml_2()),
                                                ),
                                        )
                                        .when(is_service, |el| el.child(refresh_token::button(&entity, cx))),
                                ),
                        )
                    })
                    .child(div().flex().flex_col().gap_4().children(rows)),
            )
    }
}

impl ShowDeployments {
    /// `RefreshToken`: `<router>.refreshToken` e refresca os datos do servizo.
    pub(super) fn refresh(&mut self, on_done: crate::utils::Callback, window: &mut Window, cx: &mut Context<Self>) {
        let Some(kind) = self.service_kind() else { return };
        let id = self.id.clone();
        let request = api::call(cx, move |c| async move { service_mutation(&c, kind, "refreshToken", &id).await });
        cx.spawn_in(window, async move |_, cx| {
            let result = request.await;
            cx.update(|window, cx| match result {
                Ok(()) => {
                    on_done(window, cx);
                    toast::success("Refresh updated", None, cx);
                }
                Err(_) => {
                    toast::error("Error updating the refresh token", cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// `"application"`, `"compose"`...
    pub fn kind(&self) -> &'static str {
        self.kind
    }

    pub fn id(&self) -> &str {
        &self.id
    }
}
