//! ≈ `components/dashboard/monitoring/paid/servers/show-paid-monitoring.tsx`
//! (`ShowPaidMonitoring`): métricas dun servidor co servizo de monitorización
//! (`server.getServerMetrics`), refrescadas cada `refreshInterval` agás con "All points".

use std::time::Duration;

use dokploy_api::routers::server;
use dokploy_api::schema::monitoring::ServerMetric;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::cpu_chart::cpu_chart;
use super::disk_chart::disk_chart;
use super::memory_chart::memory_chart;
use super::network_chart::network_chart;
use crate::components::dashboard::application::domains::compose_services::api_message;
use crate::components::dashboard::monitoring::paid::container::show_paid_container_monitoring::grid;
use crate::components::ui::card::card;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::select::{Select, SelectEvent};
use crate::globals::color;
use crate::utils::api;

const REFRESH_INTERVALS: [(&str, &str); 4] = [
    ("5000", "5 Seconds"),
    ("10000", "10 Seconds"),
    ("20000", "20 Seconds"),
    ("30000", "30 Seconds"),
];

const DATA_POINTS_OPTIONS: [(&str, &str); 8] = [
    ("50", "50 points"),
    ("200", "200 points"),
    ("500", "500 points"),
    ("800", "800 points"),
    ("1200", "1200 points"),
    ("1600", "1600 points"),
    ("2000", "2000 points"),
    ("all", "All points"),
];

/// `formatUptime`: `Xd Yh Zm`.
pub fn format_uptime(seconds: f64) -> String {
    let seconds = seconds.max(0.) as u64;
    let days = seconds / (24 * 60 * 60);
    let hours = (seconds % (24 * 60 * 60)) / (60 * 60);
    let minutes = (seconds % (60 * 60)) / 60;
    format!("{days}d {hours}h {minutes}m")
}

pub struct ShowPaidMonitoring {
    base_url: String,
    token: String,
    data_points: Entity<Select>,
    refresh_interval: Entity<Select>,
    /// `None` mentres carga a primeira vez (`isLoading`).
    data: Option<Vec<ServerMetric>>,
    error: Option<String>,
    _subscriptions: Vec<Subscription>,
    _poll: Option<Task<()>>,
}

impl ShowPaidMonitoring {
    pub fn new(base_url: String, token: String, cx: &mut Context<Self>) -> Self {
        let data_points = cx.new(|_| Select::new("50", 180.).placeholder("Select points").options(DATA_POINTS_OPTIONS));
        let refresh_interval =
            cx.new(|_| Select::new("5000", 180.).placeholder("Select interval").options(REFRESH_INTERVALS));
        let subscriptions = vec![
            // Outro número de puntos é outra query: volve a "cargando".
            cx.subscribe(&data_points, |this, _, _: &SelectEvent, cx| {
                this.data = None;
                this.error = None;
                this.poll(cx);
            }),
            cx.subscribe(&refresh_interval, |this, _, _: &SelectEvent, cx| this.poll(cx)),
        ];
        let mut this = Self {
            base_url,
            token,
            data_points,
            refresh_interval,
            data: None,
            error: None,
            _subscriptions: subscriptions,
            _poll: None,
        };
        this.poll(cx);
        this
    }

    /// `useQuery({ refetchInterval })`: pide agora e repite ata que se solte a vista.
    fn poll(&mut self, cx: &mut Context<Self>) {
        let points = self.data_points.read(cx).value().to_string();
        let interval: u64 = self.refresh_interval.read(cx).value().parse().unwrap_or(5000);
        let (url, token) = (self.base_url.clone(), self.token.clone());
        self._poll = Some(cx.spawn(async move |this, cx| {
            loop {
                let (url, token, points2) = (url.clone(), token.clone(), points.clone());
                let request = cx.update(|cx| {
                    api::call(cx, move |c| async move { server::get_server_metrics(&c, &url, &token, &points2).await })
                });
                let result = request.await;
                let alive = this.update(cx, |this, cx| {
                    match result {
                        Ok(data) => {
                            this.data = Some(data);
                            this.error = None;
                        }
                        Err(err) => {
                            this.data.get_or_insert_default();
                            this.error = Some(api_message(&err));
                        }
                    }
                    cx.notify();
                });
                if alive.is_err() || points == "all" {
                    break;
                }
                cx.background_executor().timer(Duration::from_millis(interval)).await;
            }
        }));
    }
}

/// `<div className="rounded-lg border text-card-foreground shadow-xs p-6">` dunha métrica.
fn stat_card(glyph: Lucide, title: &'static str, value: String) -> Div {
    card()
        .p_6()
        .bg(transparent_black())
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(icon(glyph).text_color(color::muted_foreground()))
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(title)),
        )
        .child(div().mt_2().text_2xl().font_weight(FontWeight::BOLD).child(value))
}

impl Render for ShowPaidMonitoring {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let width = f32::from(viewport.width);
        let muted = color::muted_foreground();

        let Some(data) = &self.data else {
            return div()
                .flex()
                .h(px(400.))
                .w_full()
                .items_center()
                .justify_center()
                .child(icon(Lucide::LoaderCircle).size_8().text_color(muted))
                .into_any_element();
        };
        if let Some(error) = &self.error {
            return div()
                .flex()
                .min_h(viewport.height * 0.55)
                .w_full()
                .items_center()
                .justify_center()
                .p_4()
                .child(
                    div()
                        .max_w(px(576.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .text_center()
                        .child(
                            div()
                                .mb_2()
                                .text_base()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(muted)
                                .child("Error fetching metrics"),
                        )
                        .child(div().text_sm().text_color(color::destructive()).child(error.clone()))
                        .child(div().text_sm().text_color(muted).child(format!("URL: {}", self.base_url))),
                )
                .into_any_element();
        }

        let m = data.last().cloned().unwrap_or_default();
        let labeled = |label: &'static str, select: &Entity<Select>| {
            div().child(div().text_sm().text_color(muted).child(label)).child(select.clone())
        };
        let stats = vec![
            stat_card(Lucide::Clock, "Uptime", format_uptime(m.uptime)),
            stat_card(Lucide::Cpu, "CPU Usage", format!("{}%", m.cpu)),
            stat_card(Lucide::MemoryStick, "Memory Usage", format!("{} GB / {} GB", m.mem_used_gb, m.mem_total)),
            stat_card(Lucide::HardDrive, "Disk Usage", format!("{}%", m.disk_used)),
        ];
        let stat_cols = if width >= 1280. { 4 } else if width >= 640. { 2 } else { 1 };
        let info = |title: &'static str, main: String, detail: String| {
            div()
                .flex_1()
                .min_w_0()
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(muted).child(title))
                .child(div().mt_1().child(main))
                .child(div().mt_1().text_sm().text_color(muted).child(detail))
        };
        let charts = vec![cpu_chart(data), memory_chart(data), disk_chart(&m), network_chart(data)];

        div()
            .flex()
            .flex_col()
            .gap_4()
            .pt_5()
            .pb_10()
            .w_full()
            .when(width >= 768., |el| el.px_4())
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(div().text_2xl().font_weight(FontWeight::BOLD).child("System Monitoring"))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_4()
                            .child(labeled("Data points:", &self.data_points))
                            .child(labeled("Refresh interval:", &self.refresh_interval)),
                    ),
            )
            .child(grid(stats, stat_cols))
            .child(
                card()
                    .p_6()
                    .bg(transparent_black())
                    .child(div().mb_4().text_lg().font_weight(FontWeight::MEDIUM).child("System Information"))
                    .child(
                        div()
                            .flex()
                            .gap_4()
                            .when(width < 768., |el| el.flex_col())
                            .child(info(
                                "CPU",
                                m.cpu_model.clone(),
                                format!(
                                    "{} Physical Cores ({} Threads) @ {}GHz",
                                    m.cpu_physical_cores, m.cpu_cores, m.cpu_speed
                                ),
                            ))
                            .child(info(
                                "Operating System",
                                m.distro.clone(),
                                format!("Kernel: {} ({})", m.kernel, m.arch),
                            )),
                    ),
            )
            .child(grid(charts, if width >= 1280. { 2 } else { 1 }))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::format_uptime;

    #[test]
    fn uptime_like_dokploy() {
        assert_eq!(format_uptime(0.), "0d 0h 0m");
        assert_eq!(format_uptime(90_061.), "1d 1h 1m");
    }
}
