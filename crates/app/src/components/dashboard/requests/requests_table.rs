//! ≈ `components/dashboard/requests/requests-table.tsx`: filtro por host e estado,
//! columnas visibles, ordenación, paxinación de 10 e o `Sheet` co detalle.
//!
//! `settings.readStatsLogs` faise de novo cada 1333 ms (`refetchInterval`) e ao cambiar
//! calquera parámetro, coma a clave de `useQuery`.

use std::time::{Duration, Instant};

use dokploy_api::routers::settings;
use dokploy_api::schema::access_log::{DateRange, LogEntry, Page, Sort, StatsLogs, StatsLogsInput};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use crate::components::ui::sonner;
use gpui_kit::component::popover::Popover;
use gpui_kit::component::{Placement, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::Value;

use super::columns::{self, Column, format_duration, status_variant};
use super::request_distribution_chart::REFETCH;
use super::status_request_filter::faceted_filter;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::badge::{self, Variant as BadgeVariant};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::table;
use crate::globals::{color, radius};
use crate::utils::api;

const PAGE_SIZE: usize = 10;

pub struct RequestsTable {
    date_range: Option<DateRange>,
    search: Entity<InputState>,
    /// Busca dentro do popover de estado (`CommandInput`).
    status_search: Entity<InputState>,
    pub(super) status_filter: Vec<String>,
    sorting: Option<Sort>,
    visible: [bool; 3],
    page_index: usize,
    /// Datos da clave actual (`None` = cargando).
    data: Option<StatsLogs>,
    error: Option<SharedString>,
    _subscriptions: Vec<Subscription>,
    _poll: Task<()>,
}

impl RequestsTable {
    pub fn new(date_range: Option<DateRange>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Filter by hostname..."));
        let status_search = cx.new(|cx| InputState::new(window, cx).placeholder("Status"));
        let on_change = |_: &mut Self, _: Entity<InputState>, event: &InputEvent, cx: &mut Context<Self>| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        };
        let subscriptions = vec![cx.subscribe(&search, on_change), cx.subscribe(&status_search, on_change)];

        let poll = cx.spawn(async move |this, cx| {
            let mut last: Option<(StatsLogsInput, Instant)> = None;
            loop {
                let Ok(input) = this.update(cx, |this, cx| this.input(cx)) else { break };
                let changed = last.as_ref().is_none_or(|(prev, _)| *prev != input);
                if changed || last.as_ref().is_some_and(|(_, at)| at.elapsed() >= REFETCH) {
                    if changed {
                        // Clave nova: sen datos ata que chegue a resposta (`isLoading`).
                        this.update(cx, |this, cx| {
                            this.data = None;
                            this.error = None;
                            cx.notify();
                        })
                        .ok();
                    }
                    last = Some((input.clone(), Instant::now()));
                    let sent = input.clone();
                    let Ok(request) = this.update(cx, |_, cx| {
                        api::call(cx, move |c| async move { settings::read_stats_logs(&c, &sent).await })
                    }) else {
                        break;
                    };
                    let result = request.await;
                    let alive = this.update(cx, |this, cx| {
                        if this.input(cx) != input {
                            return;
                        }
                        match result {
                            Ok(logs) => {
                                this.data = Some(logs);
                                this.error = None;
                            }
                            Err(err) => this.error = Some(format!("{err:#}").into()),
                        }
                        cx.notify();
                    });
                    if alive.is_err() {
                        break;
                    }
                }
                cx.background_executor().timer(Duration::from_millis(100)).await;
            }
        });

        Self {
            date_range,
            search,
            status_search,
            status_filter: Vec::new(),
            sorting: None,
            visible: [true; 3],
            page_index: 0,
            data: None,
            error: None,
            _subscriptions: subscriptions,
            _poll: poll,
        }
    }

    /// Entrada de `readStatsLogs` co estado actual.
    fn input(&self, cx: &App) -> StatsLogsInput {
        StatsLogsInput {
            sort: self.sorting.clone(),
            page: Some(Page {
                page_index: self.page_index,
                page_size: PAGE_SIZE,
            }),
            search: Some(self.search.read(cx).value().to_string()),
            status: Some(self.status_filter.clone()),
            date_range: self.date_range.clone(),
        }
    }

    pub fn set_date_range(&mut self, date_range: Option<DateRange>, cx: &mut Context<Self>) {
        self.date_range = date_range;
        cx.notify();
    }

    pub fn set_status_filter(&mut self, filter: Vec<String>, cx: &mut Context<Self>) {
        self.status_filter = filter;
        cx.notify();
    }

    pub fn toggle_status(&mut self, value: &str, cx: &mut Context<Self>) {
        if let Some(i) = self.status_filter.iter().position(|v| v == value) {
            self.status_filter.remove(i);
        } else {
            self.status_filter.push(value.to_string());
        }
        cx.notify();
    }

    /// `column.toggleSorting(column.getIsSorted() === "asc")`
    fn toggle_sorting(&mut self, column: Column, cx: &mut Context<Self>) {
        let asc = self.sorting.as_ref().is_some_and(|s| s.id == column.id() && !s.desc);
        self.sorting = Some(Sort {
            id: column.id().to_string(),
            desc: asc,
        });
        cx.notify();
    }

    fn page_count(&self) -> Option<usize> {
        self.data
            .as_ref()
            .filter(|d| d.total_count > 0)
            .map(|d| d.total_count.div_ceil(PAGE_SIZE))
    }

    /// `table.getCanNextPage()`: cun `pageCount` descoñecido (-1) sempre se pode.
    fn can_next(&self) -> bool {
        self.page_count().is_none_or(|count| self.page_index + 1 < count)
    }

    fn visible_columns(&self) -> Vec<Column> {
        Column::ALL.into_iter().filter(|c| self.visible[*c as usize]).collect()
    }
}

/// Abre o `Sheet` "Request log" cunha fila.
fn open_detail(log: LogEntry, window: &mut Window, cx: &mut App) {
    window.open_sheet_at(Placement::Right, cx, move |sheet, _, _| {
        let log = log.clone();
        let rows = log.0.iter().enumerate().map(|(i, (key, value))| {
            let last = i + 1 == log.0.len();
            table::row(("detail", i), last)
                .items_start()
                .child(table::cell().w(px(200.)).flex_shrink_0().font_weight(FontWeight::MEDIUM).child(key.clone()))
                .child(table::cell().flex_1().min_w_0().child(detail_value(key, value)))
        });
        let download = log.clone();
        sheet
            .size(px(740.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(div().text_lg().font_weight(FontWeight::MEDIUM).child("Request log"))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child("Details of the request log entry."),
                    ),
            )
            .child(div().id("detail-scroll").size_full().overflow_y_scroll().child(table::table().children(rows)))
            .footer(
                div().w_full().pt_6().border_t_1().border_color(color::border()).child(
                    Button::new("download-json")
                        .variant(Variant::Outline)
                        .full_width()
                        .gap_2()
                        .on_click(move |_, _, cx| download_json(&download, cx))
                        .child(icon(Lucide::Download))
                        .child("Download as JSON"),
                ),
            )
    });
}

/// `formatValue(key, value)` (e o caso especial de `RequestAddr` con botón de copiar).
fn detail_value(key: &str, value: &Value) -> AnyElement {
    let text = |v: &Value| match v {
        Value::String(s) => s.clone(),
        // React non pinta `null` nin booleanos.
        Value::Null | Value::Bool(_) => String::new(),
        other => other.to_string(),
    };
    if key == "RequestAddr" {
        let addr = text(value);
        return div()
            .flex()
            .items_center()
            .gap_2()
            .p_1()
            .rounded(radius::sm())
            .bg(color::muted())
            .child(addr.clone())
            .child(
                div()
                    .id("copy-addr")
                    .cursor_pointer()
                    .on_click(move |_, _window, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(addr.clone()));
                        sonner::success("Copied to clipboard", None, cx);
                    })
                    .child(icon(Lucide::Copy).text_color(color::muted_foreground())),
            )
            .into_any_element();
    }
    match (key, value) {
        (_, Value::Object(_) | Value::Array(_)) => div()
            .whitespace_normal()
            .child(serde_json::to_string_pretty(value).unwrap_or_default())
            .into_any_element(),
        ("Duration" | "OriginDuration" | "Overhead", v) => {
            div().child(format_duration(v.as_f64().unwrap_or(0.))).into_any_element()
        }
        ("level", v) => badge::badge(BadgeVariant::Secondary, text(v)).into_any_element(),
        ("RequestMethod", v) => badge::badge(BadgeVariant::Outline, text(v)).into_any_element(),
        ("DownstreamStatus" | "OriginStatus", v) => {
            let num = v.as_f64().unwrap_or(0.) as i64;
            if num == 0 {
                badge::badge(BadgeVariant::Secondary, "N/A").into_any_element()
            } else {
                badge::badge(status_variant(num), num.to_string()).into_any_element()
            }
        }
        (_, v) => div().whitespace_normal().child(text(v)).into_any_element(),
    }
}

/// "Download as JSON": no escritorio, diálogo de gardar en vez dun `<a download>`.
fn download_json(log: &LogEntry, cx: &mut App) {
    let json = serde_json::to_string_pretty(log).unwrap_or_default();
    let dir = std::env::var_os("HOME")
        .map(|h| std::path::PathBuf::from(h).join("Downloads"))
        .filter(|d| d.is_dir())
        .unwrap_or_else(std::env::temp_dir);
    let path = cx.prompt_for_new_path(&dir, Some("logs.json"));
    cx.spawn(async move |_| {
        if let Ok(Ok(Some(path))) = path.await
            && let Err(err) = std::fs::write(&path, json)
        {
            eprintln!("dokploy-desk: non se puido gardar {}: {err}", path.display());
        }
    })
    .detach();
}

impl Render for RequestsTable {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let viewport_width = f32::from(window.viewport_size().width);
        let columns = self.visible_columns();

        // Barra: filtro de host, filtro de estado e menú de columnas.
        let columns_menu = {
            let entity = entity.clone();
            Popover::new("columns-menu")
                .anchor(Anchor::TopRight)
                .trigger(
                    Button::new("columns")
                        .variant(Variant::Outline)
                        .child("Columns")
                        .child(div().ml_2().child(icon(Lucide::ChevronDown))),
                )
                .p_1()
                .content(move |_, _, cx| {
                    let visible = entity.read(cx).visible;
                    div().flex().flex_col().min_w(px(128.)).children(Column::ALL.into_iter().map(|column| {
                        let entity = entity.clone();
                        let checked = visible[column as usize];
                        div()
                            .id(column.id())
                            .flex()
                            .items_center()
                            .gap_2()
                            .py_1p5()
                            .pr_2()
                            .pl_8()
                            .relative()
                            .rounded(radius::sm())
                            .text_sm()
                            .cursor_pointer()
                            .hover(|s| s.bg(color::secondary()))
                            .on_click(move |_, _, cx| {
                                entity.update(cx, |t, cx| {
                                    t.visible[column as usize] = !t.visible[column as usize];
                                    cx.notify();
                                })
                            })
                            .when(checked, |el| el.child(div().absolute().left_2().child(icon(Lucide::Check))))
                            .child(column.menu_label())
                    }))
                })
        };

        let toolbar = div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().w_full().max_w(px(384.)).child(Input::new(&self.search).h_10()))
            .child(faceted_filter(
                "Status",
                entity.clone(),
                self.status_search.clone(),
                &self.status_filter,
                viewport_width,
            ))
            .child(div().ml_auto().child(columns_menu));

        // Cabeceira da táboa.
        let header = div()
            .flex()
            .items_center()
            .w_full()
            .border_b_1()
            .border_color(color::border())
            .children(columns.iter().map(|&column| {
                let (title, sortable) = column.header();
                let button = Button::new(SharedString::from(format!("sort-{}", column.id())))
                    .variant(Variant::Ghost)
                    .child(title)
                    .when(sortable, |el| {
                        el.on_click(cx.listener(move |this, _, _, cx| this.toggle_sorting(column, cx)))
                            .child(div().ml_2().child(icon(Lucide::ArrowUpDown)))
                    });
                column.apply_width(table::head()).child(button)
            }));

        // Corpo.
        let rows = self.data.as_ref().map(|d| d.data.clone()).unwrap_or_default();
        let body = if rows.is_empty() {
            let placeholder = div()
                .flex()
                .w_full()
                .h(window.viewport_size().height * 0.55)
                .items_center()
                .justify_center();
            let content = if self.data.is_none() && self.error.is_none() {
                placeholder
                    .gap_4()
                    .text_color(color::muted_foreground())
                    .child(icon(Lucide::LoaderCircle))
                    .child("Loading requests...")
            } else if let Some(err) = self.error.clone().filter(|_| self.data.is_none()) {
                placeholder.child(alert_block(AlertType::Error, err).w_full())
            } else {
                placeholder.flex_col().gap_2().child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color::muted_foreground())
                        .child("No results."),
                )
            };
            vec![table::cell().w_full().child(content).into_any_element()]
        } else {
            let count = rows.len();
            rows.into_iter()
                .enumerate()
                .map(|(i, log)| {
                    let detail = log.clone();
                    table::row(("request", i), i + 1 == count)
                        .cursor_pointer()
                        .on_click(move |_, window, cx| open_detail(detail.clone(), window, cx))
                        .children(columns.iter().map(|&column| {
                            column.apply_width(table::cell()).child(columns::cell(column, &log))
                        }))
                        .into_any_element()
                })
                .collect()
        };

        // Paxinación.
        let total = self.data.as_ref().map_or(0, |d| d.total_count);
        let start = (self.page_index * PAGE_SIZE + 1).min(total);
        let end = ((self.page_index + 1) * PAGE_SIZE).min(total);
        let can_prev = self.page_index > 0;
        let can_next = self.can_next();
        let footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .py_4()
            .when(total > 0, |el| {
                el.child(
                    div()
                        .text_sm()
                        .text_color(color::muted_foreground())
                        .child(format!("Showing {start} to {end} of {total} entries")),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new("prev")
                            .variant(Variant::Outline)
                            .size(Size::Sm)
                            .disabled(!can_prev)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.page_index = this.page_index.saturating_sub(1);
                                cx.notify();
                            }))
                            .child("Previous"),
                    )
                    .child(
                        Button::new("next")
                            .variant(Variant::Outline)
                            .size(Size::Sm)
                            .disabled(!can_next)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.page_index += 1;
                                cx.notify();
                            }))
                            .child("Next"),
                    ),
            );

        // `flex flex-col gap-6` > `mt-6 grid gap-4 pb-20` > `flex flex-col gap-4`
        div().flex().flex_col().w_full().mt_6().pb_20().child(
            div()
                .flex()
                .flex_col()
                .gap_4()
                .w_full()
                .child(toolbar)
                .child(table::table().child(header).children(body))
                .child(footer),
        )
    }
}
