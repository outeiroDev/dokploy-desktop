//! ≈ `components/dashboard/requests/show-requests.tsx` (`ShowRequests`).
//!
//! Activar/desactivar o access log de Traefik, programar a limpeza do log e, se está
//! activo, o rango de datas (últimos 3 días por defecto), a gráfica e a táboa.

use std::time::Duration;

use chrono::{DateTime, Local, NaiveDate, SecondsFormat, TimeZone, Utc};
use dokploy_api::routers::settings;
use dokploy_api::schema::access_log::{DateRange, Page, StatsLogsInput};
use gpui_kit::component::button::ButtonVariant;
use gpui_kit::component::calendar::{Calendar, CalendarEvent, CalendarState, Date};
use gpui_kit::component::input::{Input, InputState};
use crate::components::ui::sonner;
use gpui_kit::component::popover::Popover;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::WindowExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::request_distribution_chart::RequestDistributionChart;
use super::requests_table::RequestsTable;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};
use crate::router::{self, Route, Settings};
use crate::utils::api;

/// Rango seleccionado (`Date` locais, como no navegador).
#[derive(Clone, Copy, PartialEq)]
struct Range {
    from: Option<DateTime<Local>>,
    to: Option<DateTime<Local>>,
}

impl Range {
    /// `getDefaultDateRange`: dende hai 3 días ata agora.
    fn last_3_days() -> Self {
        let to = Local::now();
        Self {
            from: Some(to - chrono::Duration::days(3)),
            to: Some(to),
        }
    }

    /// `{ start: from?.toISOString(), end: to?.toISOString() }`
    fn to_api(self) -> Option<DateRange> {
        let iso = |d: DateTime<Local>| d.with_timezone(&Utc).to_rfc3339_opts(SecondsFormat::Millis, true);
        Some(DateRange {
            start: self.from.map(iso),
            end: self.to.map(iso),
        })
    }

    /// `format(d, "LLL dd, y")`
    fn label(self) -> String {
        let fmt = |d: DateTime<Local>| d.format("%b %d, %Y").to_string();
        match (self.from, self.to) {
            (Some(from), Some(to)) => format!("{} - {}", fmt(from), fmt(to)),
            (Some(from), None) => fmt(from),
            _ => "Pick a date range".into(),
        }
    }

    fn calendar_date(self) -> Date {
        Date::Range(self.from.map(|d| d.date_naive()), self.to.map(|d| d.date_naive()))
    }
}

/// O día escollido no calendario é a medianoite local (como `react-day-picker`).
fn local_midnight(date: NaiveDate) -> Option<DateTime<Local>> {
    Local.from_local_datetime(&date.and_hms_opt(0, 0, 0)?).earliest()
}

pub struct ShowRequests {
    /// `settings.haveActivateRequests` (`undefined` mentres carga = inactivo).
    is_active: Option<bool>,
    /// `readStatsLogs` con `pageSize: 1` para saber se xa hai logs.
    logs_total: usize,
    cron: Entity<InputState>,
    range: Range,
    calendar: Entity<CalendarState>,
    chart: Entity<RequestDistributionChart>,
    table: Entity<RequestsTable>,
    _subscriptions: Vec<Subscription>,
    _tasks: Vec<Task<()>>,
}

impl ShowRequests {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let range = Range::last_3_days();
        let cron = cx.new(|cx| InputState::new(window, cx).placeholder("0 0 * * *"));
        let calendar = cx.new(|cx| {
            let mut state = CalendarState::new(window, cx);
            state.set_number_of_months(2, window, cx);
            state.set_date(range.calendar_date(), window, cx);
            state
        });
        let chart = cx.new(|cx| RequestDistributionChart::new(range.to_api(), cx));
        let table = cx.new(|cx| RequestsTable::new(range.to_api(), window, cx));

        let calendar_sub = cx.subscribe_in(&calendar, window, |this, _, event: &CalendarEvent, _, cx| {
            let CalendarEvent::Selected(Date::Range(from, to)) = event else { return };
            this.set_range(
                Range {
                    from: from.and_then(local_midnight),
                    to: to.and_then(local_midnight),
                },
                cx,
            );
        });

        let mut this = Self {
            is_active: None,
            logs_total: 0,
            cron,
            range,
            calendar,
            chart,
            table,
            _subscriptions: vec![calendar_sub],
            _tasks: Vec::new(),
        };
        this.refetch_active(cx);
        this.load_cleanup_status(window, cx);
        this.poll_logs_check(cx);
        this
    }

    fn refetch_active(&mut self, cx: &mut Context<Self>) {
        let request = api::call(cx, |c| async move { settings::have_activate_requests(&c).await });
        self._tasks.push(cx.spawn(async move |this, cx| {
            if let Ok(active) = request.await {
                this.update(cx, |this, cx| {
                    this.is_active = Some(active);
                    cx.notify();
                })
                .ok();
            }
        }));
    }

    /// `setCronExpression(logCleanupStatus.cronExpression || "0 0 * * *")`
    fn load_cleanup_status(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let request = api::call(cx, |c| async move { settings::get_log_cleanup_status(&c).await });
        self._tasks.push(cx.spawn_in(window, async move |this, cx| {
            if let Ok(status) = request.await {
                this.update_in(cx, |this, window, cx| {
                    let cron = status.cron_expression.filter(|c| !c.is_empty()).unwrap_or("0 0 * * *".into());
                    this.cron.update(cx, |input, cx| input.set_value(cron, window, cx));
                })
                .ok();
            }
        }));
    }

    /// Só cando está activo, cada 5 s (`refetchInterval: 5000`).
    fn poll_logs_check(&mut self, cx: &mut Context<Self>) {
        self._tasks.push(cx.spawn(async move |this, cx| {
            loop {
                let Ok(request) = this.update(cx, |this, cx| {
                    this.is_active.unwrap_or(false).then(|| {
                        let input = StatsLogsInput {
                            page: Some(Page {
                                page_index: 0,
                                page_size: 1,
                            }),
                            ..Default::default()
                        };
                        api::call(cx, move |c| async move { settings::read_stats_logs(&c, &input).await })
                    })
                }) else {
                    break;
                };
                let wait = match request {
                    Some(request) => {
                        if let Ok(logs) = request.await {
                            this.update(cx, |this, cx| {
                                this.logs_total = logs.total_count;
                                cx.notify();
                            })
                            .ok();
                        }
                        5000
                    }
                    None => 500,
                };
                cx.background_executor().timer(Duration::from_millis(wait)).await;
            }
        }));
    }

    fn set_range(&mut self, range: Range, cx: &mut Context<Self>) {
        self.range = range;
        let api_range = range.to_api();
        self.chart.update(cx, |c, cx| c.set_date_range(api_range.clone(), cx));
        self.table.update(cx, |t, cx| t.set_date_range(api_range, cx));
        cx.notify();
    }

    fn reset_range(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let range = Range::last_3_days();
        self.calendar.update(cx, |c, cx| c.set_date(range.calendar_date(), window, cx));
        self.set_range(range, cx);
    }

    /// "Update Schedule"
    fn update_schedule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cron = self.cron.read(cx).value().to_string();
        if cron.trim().is_empty() {
            sonner::error("Please enter a valid cron expression", cx);
            return;
        }
        let request = api::call(cx, move |c| async move { settings::update_log_cleanup(&c, Some(&cron)).await });
        cx.spawn_in(window, async move |_, cx| {
            let result = request.await;
            cx.update(|_, cx| {
                match result {
                    Ok(()) => sonner::success("Log cleanup schedule updated", None, cx),
                    Err(err) => sonner::error(format!("Failed to update log cleanup schedule: {err:#}"), cx),
                };
            })
            .ok();
        })
        .detach();
    }

    /// `DialogAction` → `toggleRequests({ enable: !isActive })`.
    fn confirm_toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let active = self.is_active.unwrap_or(false);
        let this = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |dialog, _, _| {
            let this = this.clone();
            dialog
                .title(if active { "Deactivate Requests" } else { "Activate Requests" })
                .description("You will also need to restart Traefik to apply the changes")
                .show_cancel(true)
                .cancel_text("Cancel")
                .ok_text("Confirm")
                .ok_variant(if active { ButtonVariant::Danger } else { ButtonVariant::Primary })
                .on_ok(move |_, window, cx| {
                    this.update(cx, |this, cx| this.toggle(!active, window, cx)).ok();
                    true
                })
        });
    }

    fn toggle(&mut self, enable: bool, window: &mut Window, cx: &mut Context<Self>) {
        let request = api::call(cx, move |c| async move { settings::toggle_requests(&c, enable).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, _window, cx| match result {
                Ok(()) => {
                    this.refetch_active(cx);
                    let msg = if enable { "Requests activated" } else { "Requests deactivated" };
                    sonner::success(msg, None, cx);
                }
                Err(err) => {
                    sonner::error(format!("{err:#}"), cx);
                }
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ShowRequests {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.is_active.unwrap_or(false);
        let show_warning = active && self.logs_total == 0;
        let sm = f32::from(window.viewport_size().width) >= 640.;

        // CardHeader
        let header = div()
            .flex()
            .flex_col()
            .gap_1p5()
            .p_6()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .text_xl()
                    .font_weight(FontWeight::MEDIUM)
                    .child(icon(Lucide::ArrowDownUp).size_6().text_color(color::muted_foreground()))
                    .child("Requests"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(color::muted_foreground())
                    .child("See all the incoming requests that pass trough Traefik"),
            )
            .when(show_warning, |el| {
                el.child(alert_block(
                    AlertType::Warning,
                    div()
                        .flex()
                        .flex_wrap()
                        .child("When you activate, you need to reload traefik to apply the changes, you can reload traefik in\u{a0}")
                        .child(
                            div()
                                .id("go-settings")
                                .text_color(color::primary())
                                .cursor_pointer()
                                .on_click(|_, window, cx| {
                                    router::navigate(Route::Settings(Settings::Server), window, cx)
                                })
                                .child("Settings"),
                        ),
                ))
            });

        // Fila: programación da limpeza + Activate/Deactivate.
        let schedule = div()
            .flex()
            .flex_1()
            .items_center()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .min_w_32()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(relative(1.))
                            .child("Log Cleanup Schedule"),
                    )
                    .child(
                        div()
                            .id("cron-info")
                            .child(icon(Lucide::Info).text_color(color::muted_foreground()))
                            .tooltip(|window, cx| {
                                Tooltip::element(|_, _| {
                                    div().max_w(px(320.)).child(
                                        "At the scheduled time, the cleanup job will keep only the last 1000 entries in the access log file and signal Traefik to reopen its log files. The default schedule is daily at midnight (0 0 * * *).",
                                    )
                                })
                                .build(window, cx)
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .gap_4()
                    .child(div().w_full().max_w(px(240.)).child(Input::new(&self.cron).h_10()))
                    .child(
                        Button::new("update-schedule")
                            .variant(Variant::Outline)
                            .on_click(cx.listener(|this, _, window, cx| this.update_schedule(window, cx)))
                            .child("Update Schedule"),
                    ),
            );
        let controls = div()
            .flex()
            .w_full()
            .gap_4()
            .justify_end()
            .when(sm, |el| el.flex_row().items_center())
            .when(!sm, |el| el.flex_col().items_stretch())
            .child(schedule)
            .child(
                Button::new("toggle-requests")
                    .on_click(cx.listener(|this, _, window, cx| this.confirm_toggle(window, cx)))
                    .child(if active { "Deactivate" } else { "Activate" }),
            );

        let body = if active {
            let calendar = self.calendar.clone();
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .justify_end()
                        .mb_4()
                        .gap_2()
                        .child(
                            Button::new("reset-range")
                                .variant(Variant::Outline)
                                .px_3()
                                .on_click(cx.listener(|this, _, window, cx| this.reset_range(window, cx)))
                                .child("Reset to Last 3 Days"),
                        )
                        .child(
                            Popover::new("date-range")
                                .anchor(Anchor::TopRight)
                                .trigger(
                                    Button::new("date-range-trigger")
                                        .variant(Variant::Outline)
                                        .w(px(300.))
                                        .justify_start()
                                        .font_weight(FontWeight::NORMAL)
                                        .child(div().mr_2().child(icon(Lucide::Calendar)))
                                        .child(self.range.label()),
                                )
                                .p_0()
                                .content(move |_, _, _| Calendar::new(&calendar).number_of_months(2)),
                        ),
                )
                .child(self.chart.clone())
                .child(self.table.clone())
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .py_12()
                .gap_4()
                .text_color(color::muted_foreground())
                .child(icon(Lucide::CircleAlert).size_12().text_color(color::alpha(color::muted_foreground(), 0.5)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_2()
                        .text_center()
                        .child(div().text_lg().font_weight(FontWeight::MEDIUM).child("Requests are not activated"))
                        .child(div().text_sm().max_w(px(448.)).child(
                            "Activate requests to see incoming traffic statistics and monitor your application's usage. After activation, you'll need to reload Traefik for the changes to take effect.",
                        )),
                )
                .into_any_element()
        };

        // `<Card className="bg-sidebar p-1.5 sm:p-2.5 rounded-xl max-w-8xl mx-auto">`
        div().w_full().child(
            div()
                .w_full()
                .max_w(px(1360.))
                .mx_auto()
                .rounded(radius::xl())
                .bg(color::sidebar())
                .border_1()
                .border_color(color::alpha(color::foreground(), 0.1))
                .text_sm()
                .when(sm, |el| el.p_2p5())
                .when(!sm, |el| el.p_1p5())
                .child(
                    div()
                        .rounded(radius::xl())
                        .bg(color::background())
                        .shadow_md()
                        .child(header)
                        // CardContent: `space-y-2 py-8 border-t px-3 sm:px-6`
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .py_8()
                                .border_t_1()
                                .border_color(color::border())
                                .when(sm, |el| el.px_6())
                                .when(!sm, |el| el.px_3())
                                .child(controls)
                                .child(body),
                        ),
                ),
        )
    }
}
