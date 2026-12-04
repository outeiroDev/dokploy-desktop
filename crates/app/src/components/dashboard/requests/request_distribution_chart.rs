//! ≈ `components/dashboard/requests/request-distribution-chart.tsx`: peticións por hora
//! (`settings.readStats`, cada 1333 ms) nunha `AreaChart` de 200px.

use std::time::{Duration, Instant};

use chrono::{DateTime, Local};
use dokploy_api::routers::settings;
use dokploy_api::schema::access_log::{DateRange, HourlyData};
use gpui_kit::component::chart::AreaChart;
use gpui_kit::*;

use crate::utils::api;

/// `refetchInterval: 1333`
pub const REFETCH: Duration = Duration::from_millis(1333);

/// `hsl(var(--chart-1))` no tema escuro: `220 70% 50%` (o bloque `oklch` non a redefine).
pub fn chart_1() -> Hsla {
    hsla(220. / 360., 0.7, 0.5, 1.)
}

pub struct RequestDistributionChart {
    date_range: Option<DateRange>,
    stats: Vec<HourlyData>,
    _poll: Task<()>,
}

impl RequestDistributionChart {
    pub fn new(date_range: Option<DateRange>, cx: &mut Context<Self>) -> Self {
        let poll = cx.spawn(async move |this, cx| {
            // `useQuery` coa clave `dateRange`: volve pedir ao cambiar ou cada 1333 ms.
            let mut last: Option<(Option<DateRange>, Instant)> = None;
            loop {
                let Ok(range) = this.read_with(cx, |this, _| this.date_range.clone()) else {
                    break;
                };
                let due = match &last {
                    Some((prev, at)) => *prev != range || at.elapsed() >= REFETCH,
                    None => true,
                };
                if due {
                    last = Some((range.clone(), Instant::now()));
                    let Ok(request) = this.update(cx, |_, cx| {
                        let range = range.clone();
                        api::call(cx, move |c| async move { settings::read_stats(&c, range.as_ref()).await })
                    }) else {
                        break;
                    };
                    if let Ok(stats) = request.await {
                        let still = this.update(cx, |this, cx| {
                            if this.date_range == range {
                                this.stats = stats;
                                cx.notify();
                            }
                        });
                        if still.is_err() {
                            break;
                        }
                    }
                }
                cx.background_executor().timer(Duration::from_millis(100)).await;
            }
        });
        Self {
            date_range,
            stats: Vec::new(),
            _poll: poll,
        }
    }

    pub fn set_date_range(&mut self, date_range: Option<DateRange>, cx: &mut Context<Self>) {
        if self.date_range != date_range {
            self.date_range = date_range;
            self.stats.clear();
            cx.notify();
        }
    }
}

fn local(hour: &str) -> Option<DateTime<Local>> {
    DateTime::parse_from_rfc3339(hour).ok().map(|d| d.with_timezone(&Local))
}

impl Render for RequestDistributionChart {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // `ChartContainer className="aspect-auto h-[200px] w-full"`, margin top 10 / laterais 12.
        div().w_full().h(px(200.)).pt(px(10.)).px(px(12.)).child(
            AreaChart::new(self.stats.clone())
                .id("request-distribution")
                // `toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })`
                .x(|d: &HourlyData| -> SharedString {
                    local(&d.hour).map_or_else(|| d.hour.clone(), |t| t.format("%H:%M").to_string()).into()
                })
                .y(|d: &HourlyData| d.count as f64)
                .name("Count")
                .stroke(chart_1())
                .fill(chart_1().opacity(0.4))
                .natural()
                .x_axis(true)
                .y_axis(true)
                .grid(true)
                .tick_margin(1)
                // `labelFormatter`: `toLocaleString([], { month: "short", day: "numeric", hour, minute })`
                .tooltip_title(|d: &HourlyData| {
                    local(&d.hour)
                        .map_or_else(|| d.hour.clone(), |t| t.format("%b %-d, %H:%M").to_string())
                        .into()
                })
                .tooltip_value(|_, _, v| format!("{v}").into()),
        )
    }
}
