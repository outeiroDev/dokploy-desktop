//! ≈ `components/dashboard/deployments/show-queue-table.tsx` (`ShowQueueTable`).
//!
//! Traballos da cola de despregues (`deployment.queueList` cada 3 s). En cloud,
//! os activos pódense cancelar (`application|compose.cancelDeployment`).

use std::time::Duration;

use chrono::DateTime;
use dokploy_api::routers::{application, compose, deployment};
use dokploy_api::schema::deployment::QueueJob;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::badge::{self, Variant as BadgeVariant};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::table;
use crate::globals::{color, radius};
use crate::router::{self, Route};
use crate::utils::date::to_locale_string;
use crate::utils::{api, session};

const COLUMNS: [table::Column; 9] = [
    table::Column::flex(1.),
    table::Column::flex(1.8),
    table::Column::flex(1.),
    table::Column::flex(0.9),
    table::Column::flex(1.4),
    table::Column::flex(1.4),
    table::Column::flex(1.4),
    table::Column::flex(1.4),
    table::Column::fixed(180.),
];

/// `stateVariants`
fn state_variant(state: &str) -> BadgeVariant {
    match state {
        "pending" | "waiting" => BadgeVariant::Secondary,
        "active" => BadgeVariant::Yellow,
        "completed" => BadgeVariant::Green,
        "failed" => BadgeVariant::Destructive,
        _ => BadgeVariant::Outline,
    }
}

/// `formatTs`
fn format_ts(ts: Option<f64>) -> String {
    ts.and_then(|ms| DateTime::from_timestamp_millis(ms as i64))
        .map_or_else(|| "—".into(), to_locale_string)
}

/// `getJobLabel`
fn job_label(row: &QueueJob) -> String {
    if row.data.is_empty() {
        return row.id_string();
    }
    let short = |id: &str| id.chars().take(8).collect::<String>();
    if let Some(title) = row.data_str("titleLog").filter(|t| !t.is_empty()) {
        return title.to_string();
    }
    if let Some(id) = row.data_str("applicationId") {
        return format!("Application {}…", short(id));
    }
    if let Some(id) = row.data_str("composeId") {
        return format!("Compose {}…", short(id));
    }
    if let Some(id) = row.data_str("previewDeploymentId") {
        return format!("Preview {}…", short(id));
    }
    format!("{} {}", row.data_str("applicationType").unwrap_or("job"), row.id_string())
}

pub struct ShowQueueTable {
    jobs: Option<Vec<QueueJob>>,
    cancelling: bool,
    _poll: Task<()>,
}

impl ShowQueueTable {
    pub fn new(cx: &mut Context<Self>) -> Self {
        // `refetchInterval: 3000`
        let poll = cx.spawn(async move |this, cx| {
            loop {
                let Ok(request) = this.update(cx, |_, cx| {
                    api::call(cx, |c| async move { deployment::queue_list(&c).await })
                }) else {
                    break;
                };
                let result = request.await;
                if this
                    .update(cx, |this, cx| {
                        match result {
                            Ok(jobs) => this.jobs = Some(jobs),
                            Err(err) => {
                                eprintln!("dokploy-desk: deployment.queueList: {err:#}");
                                this.jobs.get_or_insert_default();
                            }
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
                cx.background_executor().timer(Duration::from_secs(3)).await;
            }
        });
        Self {
            jobs: None,
            cancelling: false,
            _poll: poll,
        }
    }

    fn cancel(&mut self, row: &QueueJob, cx: &mut Context<Self>) {
        let app = row.data_str("applicationId").map(str::to_string);
        let comp = row.data_str("composeId").map(str::to_string);
        self.cancelling = true;
        cx.notify();
        let request = api::call(cx, move |c| async move {
            match (app, comp) {
                (Some(id), _) => application::cancel_deployment(&c, &id).await,
                (None, Some(id)) => compose::cancel_deployment(&c, &id).await,
                (None, None) => Ok(()),
            }
        });
        cx.spawn(async move |this, cx| {
            let _ = request.await;
            this.update(cx, |this, cx| {
                this.cancelling = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ShowQueueTable {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let min_height = window.viewport_size().height * 0.3;
        let Some(jobs) = &self.jobs else {
            return div()
                .flex()
                .gap_4()
                .w_full()
                .items_center()
                .justify_center()
                .min_h(min_height)
                .text_color(color::muted_foreground())
                .child(icon(Lucide::LoaderCircle))
                .child("Loading queue...")
                .into_any_element();
        };
        let is_cloud = session::session(cx).read(cx).is_cloud;

        let head = table::column_header(
            &COLUMNS,
            ["Job ID", "Label", "Type", "State", "Added", "Processed", "Finished", "Error", "Actions"]
                .map(|h| div().child(h).into_any_element())
                .into(),
        );

        let body: Vec<AnyElement> = if jobs.is_empty() {
            vec![
                table::full_row(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .py_12()
                        .min_h(min_height)
                        .text_color(color::muted_foreground())
                        .child(icon(Lucide::ListTodo).size_8())
                        .child(div().font_weight(FontWeight::MEDIUM).child("Queue is empty"))
                        .child(div().text_sm().child("Deployment jobs will appear here when they are queued.")),
                )
                .into_any_element(),
            ]
        } else {
            let count = jobs.len();
            jobs.clone()
                .into_iter()
                .enumerate()
                .map(|(i, row)| {
                    let link = row
                        .service_path
                        .as_ref()
                        .and_then(|p| p.href.as_deref())
                        .and_then(Route::parse);
                    let can_cancel = is_cloud
                        && row.state == "active"
                        && (row.data_str("applicationId").is_some() || row.data_str("composeId").is_some());
                    let ts = |v| div().text_xs().text_color(color::muted_foreground()).child(format_ts(v));
                    let actions = div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .map(|el| match link {
                            Some(route) => el.child(
                                Button::new(("queue-service", i))
                                    .variant(Variant::Ghost)
                                    .size(Size::Sm)
                                    .on_click(move |_, window, cx| router::navigate(route.clone(), window, cx))
                                    .child(div().mr_1().child(icon(Lucide::ArrowRight)))
                                    .child("Service"),
                            ),
                            None => el.child(div().text_xs().text_color(color::muted_foreground()).child("—")),
                        })
                        .when(can_cancel, |el| {
                            let job = row.clone();
                            el.child(
                                Button::new(("queue-cancel", i))
                                    .variant(Variant::Ghost)
                                    .size(Size::Sm)
                                    .disabled(self.cancelling)
                                    .on_click(cx.listener(move |this, _, _, cx| this.cancel(&job, cx)))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .text_color(color::destructive())
                                            .child(div().mr_1().child(icon(Lucide::CircleX)))
                                            .child("Cancel"),
                                    ),
                            )
                        });
                    table::column_row(
                        ("queue-row", i),
                        &COLUMNS,
                        vec![
                            div().font_family("monospace").text_xs().truncate().child(row.id_string()).into_any_element(),
                            div().truncate().max_w(px(200.)).child(job_label(&row)).into_any_element(),
                            div()
                                .child(
                                    row.data_str("applicationType")
                                        .map(str::to_string)
                                        .or(row.name.clone())
                                        .unwrap_or_else(|| "—".into()),
                                )
                                .into_any_element(),
                            badge::badge(state_variant(&row.state), row.state.clone()).into_any_element(),
                            ts(row.timestamp).into_any_element(),
                            ts(row.processed_on).into_any_element(),
                            ts(row.finished_on).into_any_element(),
                            div()
                                .max_w(px(180.))
                                .truncate()
                                .text_xs()
                                .text_color(color::destructive())
                                .child(row.failed_reason.clone().unwrap_or_else(|| "—".into()))
                                .into_any_element(),
                            actions.into_any_element(),
                        ],
                        i + 1 == count,
                    )
                    .into_any_element()
                })
                .collect()
        };

        div()
            .flex()
            .flex_col()
            .rounded(radius::md())
            .border_1()
            .border_color(color::border())
            .child(head)
            .children(body)
            .into_any_element()
    }
}
