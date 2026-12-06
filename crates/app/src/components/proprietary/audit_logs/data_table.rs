//! ≈ `components/proprietary/audit-logs/data-table.tsx`: filtros (usuario, nome, acción,
//! recurso, rango de datas), "Export", visibilidade de columnas, a táboa (ordenación local
//! da páxina) e a paxinación do servidor ("Rows per page", "Page x of y").
//!
//! É controlada coma en Dokploy: os filtros viven aquí pero cada cambio emítese
//! (`onFilterChange`, `onPageChange`, `onPageSizeChange`) e `show_audit_logs` fai a query.

use std::collections::HashSet;

use chrono::{DateTime, Local, NaiveDate, SecondsFormat, TimeZone, Utc};
use dokploy_api::routers::proprietary::audit_log::{AuditLog, Filters};
use gpui_kit::component::calendar::{Calendar, CalendarEvent, CalendarState, Date};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::popover::Popover;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::columns::{self, COLUMNS, IDS};
use super::export_audit_logs::ExportAuditLogs;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::dropdown_menu::{self, Entry};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::input;
use crate::components::ui::select::{Select, SelectEvent};
use crate::components::ui::table::{self, Column, TableState};
use crate::globals::color;

/// `ACTION_OPTIONS`
const ACTION_OPTIONS: [(&str, &str); 9] = [
    ("create", "Created"),
    ("update", "Updated"),
    ("delete", "Deleted"),
    ("deploy", "Deployed"),
    ("cancel", "Cancelled"),
    ("redeploy", "Redeployed"),
    ("login", "Login"),
    ("logout", "Logout"),
    ("download", "Downloaded"),
];

/// `RESOURCE_OPTIONS`
const RESOURCE_OPTIONS: [(&str, &str); 15] = [
    ("project", "Projects"),
    ("service", "Applications / Services"),
    ("environment", "Environments"),
    ("deployment", "Deployments"),
    ("user", "Users"),
    ("customRole", "Custom Roles"),
    ("domain", "Domains"),
    ("certificate", "Certificates"),
    ("registry", "Registries"),
    ("server", "Remote Servers"),
    ("sshKey", "SSH Keys"),
    ("gitProvider", "Git Providers"),
    ("notification", "Notifications"),
    ("settings", "Settings"),
    ("session", "Sessions (Login/Logout)"),
];

/// `PAGE_SIZE_OPTIONS`
const PAGE_SIZE_OPTIONS: [usize; 4] = [25, 50, 100, 200];

const ALL: &str = "__all__";

/// `DateRange` de react-day-picker (días locais).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DateRange {
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
}

impl DateRange {
    fn is_set(self) -> bool {
        self.from.is_some()
    }

    /// `format(from, "MMM d") – format(to, "MMM d, yyyy")` ou só `from`.
    pub fn label(self) -> Option<String> {
        let from = self.from?;
        Some(match self.to {
            Some(to) => format!("{} – {}", from.format("%b %-d"), to.format("%b %-d, %Y")),
            None => from.format("%b %-d, %Y").to_string(),
        })
    }

    /// `{ from, to: endOfDay(to) }` en ISO (`Date.toISOString()`).
    pub fn to_api(self) -> (Option<String>, Option<String>) {
        let iso = |d: DateTime<Local>| d.with_timezone(&Utc).to_rfc3339_opts(SecondsFormat::Millis, true);
        let at = |date: NaiveDate, h, m, s, ms| {
            date.and_hms_milli_opt(h, m, s, ms)
                .and_then(|dt| Local.from_local_datetime(&dt).earliest())
                .map(iso)
        };
        (
            self.from.and_then(|d| at(d, 0, 0, 0, 0)),
            self.to.and_then(|d| at(d, 23, 59, 59, 999)),
        )
    }
}

/// `AuditLogFilters`
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AuditLogFilters {
    pub user_email: String,
    pub resource_name: String,
    pub action: String,
    pub resource_type: String,
    pub date_range: DateRange,
}

impl AuditLogFilters {
    /// `hasFilters`
    pub fn has_filters(&self) -> bool {
        !self.user_email.is_empty()
            || !self.resource_name.is_empty()
            || !self.action.is_empty()
            || !self.resource_type.is_empty()
            || self.date_range.is_set()
    }

    /// `appliedFilters` cos textos xa con debounce.
    pub fn applied(&self, user_email: &str, resource_name: &str) -> Filters {
        let some = |s: &str| (!s.is_empty()).then(|| s.to_string());
        let (from, to) = self.date_range.to_api();
        Filters {
            user_email: some(user_email),
            resource_name: some(resource_name),
            action: some(&self.action),
            resource_type: some(&self.resource_type),
            from,
            to,
        }
    }
}

pub enum DataTableEvent {
    /// `onFilterChange(key, value)`: `text` se cambiou `userEmail` ou `resourceName`.
    Filter { text: bool },
    Page(usize),
    PageSize(usize),
}

impl EventEmitter<DataTableEvent> for DataTable {}

pub struct DataTable {
    data: Vec<AuditLog>,
    total: usize,
    page_index: usize,
    page_size: usize,
    is_loading: bool,
    user_email: Entity<InputState>,
    resource_name: Entity<InputState>,
    action: Entity<Select>,
    resource_type: Entity<Select>,
    page_size_select: Entity<Select>,
    calendar: Entity<CalendarState>,
    date_range: DateRange,
    /// `sorting` (`[{ id: "createdAt", desc: true }]`).
    sorting: TableState,
    /// `columnVisibility`: columnas agochadas.
    hidden: HashSet<usize>,
    export: Entity<ExportAuditLogs>,
    _subs: Vec<Subscription>,
}

impl DataTable {
    pub fn new(page_size: usize, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let user_email = input::state("Filter by user...", window, cx);
        let resource_name = input::state("Filter by name...", window, cx);
        let action = cx.new(|_| {
            Select::new(ALL, 160.)
                .placeholder("All actions")
                .options(std::iter::once((ALL, "All actions")).chain(ACTION_OPTIONS))
        });
        let resource_type = cx.new(|_| {
            Select::new(ALL, 200.)
                .placeholder("All resources")
                .options(std::iter::once((ALL, "All resources")).chain(RESOURCE_OPTIONS))
        });
        let page_size_select = cx.new(|_| {
            Select::new(page_size.to_string(), 80.)
                .small()
                .options(PAGE_SIZE_OPTIONS.map(|s| (s.to_string(), s.to_string())))
        });
        let calendar = cx.new(|cx| {
            let mut state = CalendarState::new(window, cx);
            state.set_number_of_months(2, window, cx);
            // `mode="range"`
            state.set_date(Date::Range(None, None), window, cx);
            state
        });
        let text_changed = |_: &mut Self, _: Entity<InputState>, e: &InputEvent, cx: &mut Context<Self>| {
            if matches!(e, InputEvent::Change) {
                cx.emit(DataTableEvent::Filter { text: true });
                cx.notify();
            }
        };
        let select_changed = |_: &mut Self, _: Entity<Select>, _: &SelectEvent, cx: &mut Context<Self>| {
            cx.emit(DataTableEvent::Filter { text: false });
            cx.notify();
        };
        let subs = vec![
            cx.subscribe(&user_email, text_changed),
            cx.subscribe(&resource_name, text_changed),
            cx.subscribe(&action, select_changed),
            cx.subscribe(&resource_type, select_changed),
            cx.subscribe(&page_size_select, |_, select, _: &SelectEvent, cx| {
                if let Ok(size) = select.read(cx).value().parse() {
                    cx.emit(DataTableEvent::PageSize(size));
                }
            }),
            cx.subscribe(&calendar, |this, _, event: &CalendarEvent, cx| {
                let CalendarEvent::Selected(Date::Range(from, to)) = event else { return };
                this.date_range = DateRange { from: *from, to: *to };
                cx.emit(DataTableEvent::Filter { text: false });
                cx.notify();
            }),
        ];
        Self {
            data: Vec::new(),
            total: 0,
            page_index: 0,
            page_size,
            is_loading: true,
            user_email,
            resource_name,
            action,
            resource_type,
            page_size_select,
            calendar,
            date_range: DateRange::default(),
            sorting: TableState::new(Some((0, true)), page_size),
            hidden: HashSet::new(),
            export: cx.new(|_| ExportAuditLogs::new()),
            _subs: subs,
        }
    }

    /// `filters` (o estado sen debounce).
    pub fn filters(&self, cx: &App) -> AuditLogFilters {
        let select = |s: &Entity<Select>| {
            let v = s.read(cx).value().to_string();
            if v == ALL { String::new() } else { v }
        };
        AuditLogFilters {
            user_email: self.user_email.read(cx).value().to_string(),
            resource_name: self.resource_name.read(cx).value().to_string(),
            action: select(&self.action),
            resource_type: select(&self.resource_type),
            date_range: self.date_range,
        }
    }

    /// As props que veñen de `AuditLogsContent`.
    #[allow(clippy::too_many_arguments)]
    pub fn set_props(
        &mut self,
        data: Vec<AuditLog>,
        total: usize,
        export_limit: Option<usize>,
        page_index: usize,
        page_size: usize,
        applied: Filters,
        is_loading: bool,
        cx: &mut Context<Self>,
    ) {
        self.data = data;
        self.total = total;
        self.page_index = page_index;
        self.page_size = page_size;
        self.is_loading = is_loading;
        self.export.update(cx, |e, cx| e.set_props(applied, total, export_limit, cx));
        cx.notify();
    }

    /// O botón "Clear": baleira todos os filtros.
    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for state in [&self.user_email, &self.resource_name] {
            state.update(cx, |s, cx| s.set_value("", window, cx));
        }
        for select in [&self.action, &self.resource_type] {
            select.update(cx, |s, cx| s.set_value(ALL, cx));
        }
        self.date_range = DateRange::default();
        self.calendar.update(cx, |c, cx| c.set_date(Date::Range(None, None), window, cx));
        cx.emit(DataTableEvent::Filter { text: true });
        cx.notify();
    }

    fn toolbar(&self, has_filters: bool, cx: &mut Context<Self>) -> Div {
        let calendar = self.calendar.clone();
        let label = self.date_range.label();
        let date_button = Button::new("audit-date-range-trigger")
            .variant(Variant::Outline)
            .size(Size::Sm)
            .font_weight(FontWeight::NORMAL)
            .child(icon(Lucide::Calendar))
            .map(|b| match label {
                Some(l) => b.child(l),
                None => b.child(div().text_color(color::muted_foreground()).child("Date range")),
            });
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap_2()
            .child(div().w(px(320.)).child(input::input(&self.user_email, px(320.))))
            .child(div().w(px(320.)).child(input::input(&self.resource_name, px(320.))))
            .child(self.action.clone())
            .child(self.resource_type.clone())
            .child(
                Popover::new("audit-date-range")
                    .anchor(Anchor::TopLeft)
                    .trigger(date_button)
                    .p_0()
                    .content(move |_, _, _| Calendar::new(&calendar).number_of_months(2)),
            )
            .when(has_filters, |el| {
                el.child(
                    Button::new("audit-clear-filters")
                        .variant(Variant::Ghost)
                        .size(Size::Sm)
                        .text_color(color::muted_foreground())
                        .on_click(cx.listener(|this, _, window, cx| this.clear(window, cx)))
                        .child(icon(Lucide::X))
                        .child("Clear"),
                )
            })
            .child(
                div()
                    .ml_auto()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(self.export.clone())
                    .child(self.columns_menu(cx)),
            )
    }

    /// "Columns": `DropdownMenuCheckboxItem` por columna (`capitalize` do `col.id`).
    fn columns_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let hidden = self.hidden.clone();
        let trigger = Button::new("audit-columns-trigger")
            .variant(Variant::Outline)
            .child("Columns")
            .child(icon(Lucide::ChevronDown));
        dropdown_menu::dropdown("audit-columns", trigger, true, None, move |dismiss, _, _| {
            IDS.iter()
                .enumerate()
                .map(|(i, id)| {
                    let (this, dismiss) = (this.clone(), dismiss.clone());
                    let visible = !hidden.contains(&i);
                    Entry::Element(
                        dropdown_menu::item(("audit-column", i))
                            .relative()
                            .pl_8()
                            .on_click(move |_, window, cx| {
                                dismiss(window, cx);
                                this.update(cx, |this, cx| {
                                    if !this.hidden.remove(&i) {
                                        this.hidden.insert(i);
                                    }
                                    cx.notify();
                                })
                                .ok();
                            })
                            .when(visible, |el| el.child(div().absolute().left_2().child(icon(Lucide::Check))))
                            .child(columns::capitalize(id))
                            .into_any_element(),
                    )
                })
                .collect()
        })
    }

    fn footer(&self, cx: &mut Context<Self>) -> Div {
        let page_count = self.total.div_ceil(self.page_size.max(1));
        let page = self.page_index;
        div()
            .flex()
            .items_center()
            .justify_between()
            .text_sm()
            .text_color(color::muted_foreground())
            .child(format!("{} {} total", self.total, if self.total == 1 { "entry" } else { "entries" }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().whitespace_nowrap().child("Rows per page"))
                            .child(self.page_size_select.clone()),
                    )
                    .child(div().whitespace_nowrap().child(format!("Page {} of {}", page + 1, page_count.max(1))))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                Button::new("audit-prev")
                                    .variant(Variant::Outline)
                                    .size(Size::Sm)
                                    .disabled(page == 0)
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.emit(DataTableEvent::Page(page.saturating_sub(1)))
                                    }))
                                    .child("Previous"),
                            )
                            .child(
                                Button::new("audit-next")
                                    .variant(Variant::Outline)
                                    .size(Size::Sm)
                                    .disabled(page + 1 >= page_count)
                                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(DataTableEvent::Page(page + 1))))
                                    .child("Next"),
                            ),
                    ),
            )
    }
}

impl Render for DataTable {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_filters = self.filters(cx).has_filters();
        let visible: Vec<usize> = (0..COLUMNS.len()).filter(|i| !self.hidden.contains(i)).collect();
        let columns: Vec<Column> = visible.iter().map(|&i| COLUMNS[i]).collect();
        let header_visible = visible.clone();
        let this = cx.entity().downgrade();
        let header = table::sortable_header(&columns, move |i, _, cx| {
            let column = header_visible[*i];
            this.update(cx, |this, cx| {
                this.sorting.toggle_sort(column);
                cx.notify();
            })
            .ok();
        });

        let body: Vec<AnyElement> = if self.is_loading {
            vec![table::message_row("Loading...").into_any_element()]
        } else if self.data.is_empty() {
            vec![table::message_row("No audit logs found.").into_any_element()]
        } else {
            let mut rows = self.data.clone();
            self.sorting.sort(&mut rows, columns::compare);
            let len = rows.len();
            rows.iter()
                .enumerate()
                .map(|(i, log)| {
                    let all = columns::cells(i, log);
                    let cells: Vec<AnyElement> = all
                        .into_iter()
                        .enumerate()
                        .filter(|(c, _)| visible.contains(c))
                        .map(|(_, cell)| cell)
                        .collect();
                    table::data_row(("audit-row", i), &columns, cells, i + 1 == len).into_any_element()
                })
                .collect()
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .child(self.toolbar(has_filters, cx))
            .child(table::data_table(header, body))
            .child(self.footer(cx))
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::{AuditLogFilters, DateRange};

    #[test]
    fn date_range_label_and_api() {
        let d = |m, day| NaiveDate::from_ymd_opt(2026, m, day);
        assert_eq!(DateRange::default().label(), None);
        let range = DateRange { from: d(1, 5), to: d(2, 3) };
        assert_eq!(range.label().unwrap(), "Jan 5 – Feb 3, 2026");
        assert_eq!(DateRange { from: d(1, 5), to: None }.label().unwrap(), "Jan 5, 2026");
        let (from, to) = range.to_api();
        assert!(from.unwrap().ends_with('Z'));
        assert!(to.unwrap().ends_with(".999Z"));
    }

    #[test]
    fn applied_filters_drop_empty() {
        let f = AuditLogFilters {
            action: "create".into(),
            ..Default::default()
        };
        assert!(f.has_filters());
        let applied = f.applied("", "web");
        assert_eq!(applied.user_email, None);
        assert_eq!(applied.resource_name.as_deref(), Some("web"));
        assert_eq!(applied.action.as_deref(), Some("create"));
        assert!(!AuditLogFilters::default().has_filters());
    }
}
