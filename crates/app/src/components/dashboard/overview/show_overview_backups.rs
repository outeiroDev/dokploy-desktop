//! ≈ `components/dashboard/overview/show-overview-backups.tsx` (`ShowOverviewBackups`).
//!
//! Historial de backups (BD e volumes) con filtros por destino e servizo, orde por
//! data e botón Refresh. Como en Dokploy, só se pide unha vez (`staleTime: Infinity`).

use dokploy_api::routers::overview;
use dokploy_api::schema::ServiceKind;
use dokploy_api::schema::overview::{OverviewBackup, OverviewIcon, backup_icon, parse_date};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{empty_state, loading_state};
use crate::components::icons::data_tools_icons::db_engine_icon;
use crate::components::ui::badge::{self, Variant as BadgeVariant};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::select::{Select, SelectEvent};
use crate::components::ui::{card, table};
use crate::globals::color;
use crate::router::{self, Route};
use crate::utils::api;
use crate::utils::date::to_locale_string;

const COLUMNS: [table::Column; 5] = [
    table::Column::flex(1.4),
    table::Column::flex(2.),
    table::Column::flex(1.2),
    table::Column::flex(1.),
    table::Column::flex(1.),
];

/// `STATUS_VARIANT`
fn status_variant(status: &str) -> BadgeVariant {
    match status {
        "done" => BadgeVariant::Default,
        "running" => BadgeVariant::Secondary,
        "error" | "cancelled" => BadgeVariant::Destructive,
        _ => BadgeVariant::Secondary,
    }
}

/// `detailHref`
fn detail_route(row: &OverviewBackup) -> Option<Route> {
    Some(Route::Service {
        project_id: row.project_id.clone()?,
        environment_id: row.environment_id.clone()?,
        kind: ServiceKind::from_router(&row.service_owner_type)?,
        service_id: row.service_owner_id.clone()?,
        tab: None,
    })
}

/// `renderRowIcon`
fn row_icon(row: &OverviewBackup) -> AnyElement {
    match backup_icon(row) {
        OverviewIcon::Db(engine) => db_engine_icon(&engine, px(20.))
            .map_or_else(|| div().size_5().into_any_element(), IntoElement::into_any_element),
        OverviewIcon::WebServer => icon(Lucide::Server)
            .size_5()
            .text_color(color::muted_foreground())
            .into_any_element(),
        OverviewIcon::Generic(kind) if kind == "compose" => icon(Lucide::CircuitBoard).size_5().into_any_element(),
        _ => icon(Lucide::Globe).size_5().into_any_element(),
    }
}

enum Load {
    Fetching,
    Failed,
    Ready(Vec<OverviewBackup>),
}

pub struct ShowOverviewBackups {
    backups: Load,
    /// `isFetching` (tamén durante un refresco con datos xa cargados).
    fetching: bool,
    destination: Entity<Select>,
    service: Entity<Select>,
    newest_first: bool,
    _subscriptions: Vec<Subscription>,
    _load: Option<Task<()>>,
}

impl ShowOverviewBackups {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let destination = cx.new(|_| Select::new("all", 180.).placeholder("Destination"));
        let service = cx.new(|_| Select::new("all", 180.).placeholder("Service"));
        let subscriptions = vec![
            cx.subscribe(&destination, |_, _, _: &SelectEvent, cx| cx.notify()),
            cx.subscribe(&service, |_, _, _: &SelectEvent, cx| cx.notify()),
        ];
        let mut this = Self {
            backups: Load::Fetching,
            fetching: true,
            destination,
            service,
            newest_first: true,
            _subscriptions: subscriptions,
            _load: None,
        };
        this.refetch(cx);
        this
    }

    fn refetch(&mut self, cx: &mut Context<Self>) {
        self.fetching = true;
        cx.notify();
        let request = api::call(cx, |c| async move { overview::backups(&c).await });
        self._load = Some(cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.fetching = false;
                match result {
                    Ok(rows) => {
                        this.update_options(&rows, cx);
                        this.backups = Load::Ready(rows);
                    }
                    Err(err) => {
                        eprintln!("dokploy-desk: overview.backups: {err:#}");
                        this.backups = Load::Failed;
                    }
                }
                cx.notify();
            })
            .ok();
        }));
    }

    /// `destinations` e `services` (únicos, na orde de aparición).
    fn update_options(&self, rows: &[OverviewBackup], cx: &mut Context<Self>) {
        let mut destinations: Vec<(String, String)> = vec![("all".into(), "All destinations".into())];
        let mut services: Vec<(String, String)> = vec![("all".into(), "All services".into())];
        for row in rows {
            match destinations.iter_mut().find(|(id, _)| *id == row.destination_id) {
                Some(entry) => entry.1 = row.destination_name.clone(),
                None => destinations.push((row.destination_id.clone(), row.destination_name.clone())),
            }
            if let Some(owner) = &row.service_owner_id {
                match services.iter_mut().find(|(id, _)| id == owner) {
                    Some(entry) => entry.1 = row.service_name.clone(),
                    None => services.push((owner.clone(), row.service_name.clone())),
                }
            }
        }
        self.destination.update(cx, |s, cx| s.set_options(destinations, cx));
        self.service.update(cx, |s, cx| s.set_options(services, cx));
    }

    fn rows(&self, cx: &App) -> Vec<OverviewBackup> {
        let Load::Ready(backups) = &self.backups else {
            return Vec::new();
        };
        let destination = self.destination.read(cx).value().clone();
        let service = self.service.read(cx).value().clone();
        let mut rows: Vec<OverviewBackup> = backups
            .iter()
            .filter(|r| {
                (destination == "all" || r.destination_id == destination.as_ref())
                    && (service == "all" || r.service_owner_id.as_deref() == Some(service.as_ref()))
            })
            .cloned()
            .collect();
        rows.sort_by_key(|r| parse_date(&r.created_at));
        if self.newest_first {
            rows.reverse();
        }
        rows
    }
}

impl Render for ShowOverviewBackups {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fetched = !matches!(self.backups, Load::Fetching);
        let failed = matches!(self.backups, Load::Failed);
        let rows = self.rows(cx);

        let refresh = Button::new("backups-refresh")
            .size(Size::Sm)
            .disabled(self.fetching)
            .on_click(cx.listener(|this, _, _, cx| this.refetch(cx)))
            .child(icon(if self.fetching { Lucide::LoaderCircle } else { Lucide::RefreshCw }))
            .child("Refresh");

        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap_1()
                    .text_lg()
                    .font_weight(FontWeight::MEDIUM)
                    .child("Backups")
                    .when(fetched, |el| {
                        el.child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::NORMAL)
                                .text_color(color::muted_foreground())
                                .child(format!("({})", rows.len())),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .when(fetched, |el| {
                        el.child(self.destination.clone())
                            .child(self.service.clone())
                            .child(
                                Button::new("backups-sort")
                                    .variant(Variant::Outline)
                                    .size(Size::Sm)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.newest_first = !this.newest_first;
                                        cx.notify();
                                    }))
                                    .child(div().mr_2().child(icon(Lucide::ArrowUpDown)))
                                    .child(if self.newest_first { "Newest first" } else { "Oldest first" }),
                            )
                    })
                    .child(refresh),
            );

        let body = if !fetched {
            loading_state("Loading backups...").into_any_element()
        } else if failed {
            empty_state("Failed to load backups.")
                .child(
                    Button::new("backups-retry")
                        .variant(Variant::Outline)
                        .size(Size::Sm)
                        .on_click(cx.listener(|this, _, _, cx| this.refetch(cx)))
                        .child(div().text_color(color::foreground()).child("Retry")),
                )
                .into_any_element()
        } else if rows.is_empty() {
            empty_state("No backups match the current filters.").into_any_element()
        } else {
            let head = table::column_header(
                &COLUMNS,
                ["Date", "Service", "Destination", "Kind", "Status"]
                    .map(|h| div().child(h).into_any_element())
                    .into(),
            );
            let count = rows.len();
            let body_rows = rows.iter().enumerate().map(|(i, row)| {
                let name = match detail_route(row) {
                    Some(route) => div()
                        .id(("backup-link", i))
                        .cursor_pointer()
                        .hover(|s| s.underline())
                        .on_click(move |_, window, cx| router::navigate(route.clone(), window, cx))
                        .child(row.service_name.clone())
                        .into_any_element(),
                    None => div().child(row.service_name.clone()).into_any_element(),
                };
                table::column_row(
                    ("backup-row", i),
                    &COLUMNS,
                    vec![
                        div()
                            .text_sm()
                            .child(parse_date(&row.created_at).map_or_else(String::new, to_locale_string))
                            .into_any_element(),
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .child(row_icon(row))
                            .child(name)
                            .into_any_element(),
                        div().truncate().child(row.destination_name.clone()).into_any_element(),
                        badge::badge(
                            BadgeVariant::Outline,
                            if row.kind == "backup" { "Database" } else { "Volume" },
                        )
                        .into_any_element(),
                        div()
                            .children(
                                row.status
                                    .clone()
                                    .map(|s| badge::badge(status_variant(&s), s)),
                            )
                            .into_any_element(),
                    ],
                    i + 1 == count,
                )
            });
            div().flex().flex_col().child(head).children(body_rows).into_any_element()
        };

        card::sidebar_card().child(card::inner().p_6().gap_4().child(header).child(body))
    }
}
