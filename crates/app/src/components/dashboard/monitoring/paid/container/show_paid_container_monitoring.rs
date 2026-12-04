//! ≈ `paid/container/show-paid-container-monitoring.tsx` (`ContainerPaidMonitoring`):
//! métricas dun contedor co servizo de monitorización (`user.getContainerMetrics`),
//! refrescadas cada `refreshInterval` agás con "All points".

use std::time::Duration;

use dokploy_api::routers::user;
use dokploy_api::schema::monitoring::ContainerMetric;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::container_block_chart::container_block_chart;
use super::container_cpu_chart::container_cpu_chart;
use super::container_memory_chart::container_memory_chart;
use super::container_network_chart::container_network_chart;
use crate::components::dashboard::application::domains::compose_services::api_message;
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

pub struct ContainerPaidMonitoring {
    app_name: String,
    base_url: String,
    token: String,
    data_points: Entity<Select>,
    refresh_interval: Entity<Select>,
    /// `None` mentres carga a primeira vez (`isLoading`).
    data: Option<Vec<ContainerMetric>>,
    error: Option<String>,
    _subscriptions: Vec<Subscription>,
    _poll: Option<Task<()>>,
}

impl ContainerPaidMonitoring {
    pub fn new(app_name: String, base_url: String, token: String, cx: &mut Context<Self>) -> Self {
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
            app_name,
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
        if self.app_name.is_empty() {
            // `enabled: !!appName`
            self._poll = None;
            return;
        }
        let points = self.data_points.read(cx).value().to_string();
        let interval: u64 = self.refresh_interval.read(cx).value().parse().unwrap_or(5000);
        let (url, token, app_name) = (self.base_url.clone(), self.token.clone(), self.app_name.clone());
        self._poll = Some(cx.spawn(async move |this, cx| {
            loop {
                let (url, token, app_name, points2) = (url.clone(), token.clone(), app_name.clone(), points.clone());
                let request = cx.update(|cx| {
                    api::call(cx, move |c| async move {
                        user::get_container_metrics(&c, &url, &token, &app_name, &points2).await
                    })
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

/// `<Card className="p-6 bg-transparent">` dunha métrica.
fn stat_card(glyph: Lucide, title: &'static str, value: String, detail: Option<String>) -> Div {
    card()
        .flex_1()
        .min_w_0()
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
        .when_some(detail, |el, d| el.child(div().mt_1().text_sm().text_color(color::muted_foreground()).child(d)))
}

/// Reparte `items` en filas de `cols` columnas (`grid grid-cols-N gap-4`).
pub fn grid(items: Vec<Div>, cols: usize) -> Div {
    let mut rows = Vec::new();
    let mut items = items.into_iter().peekable();
    while items.peek().is_some() {
        let row: Vec<Div> = items.by_ref().take(cols).map(|c| div().flex_1().min_w_0().child(c)).collect();
        let missing = cols - row.len();
        rows.push(
            div()
                .flex()
                .gap_4()
                .children(row)
                .children((0..missing).map(|_| div().flex_1().min_w_0())),
        );
    }
    div().flex().flex_col().gap_4().children(rows)
}

impl Render for ContainerPaidMonitoring {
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
                .mt_5()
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
                        .child(
                            div()
                                .mb_2()
                                .flex()
                                .gap_1()
                                .text_base()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(muted)
                                .child("Error fetching metrics for")
                                .child(div().font_weight(FontWeight::BOLD).text_color(color::primary()).child(self.app_name.clone())),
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
            stat_card(Lucide::Cpu, "CPU Usage", format!("{}%", m.cpu), None),
            stat_card(
                Lucide::MemoryStick,
                "Memory Usage",
                format!("{}%", m.memory.percentage),
                Some(format!("{} {} / {} {}", m.memory.used, m.memory.unit, m.memory.total, m.memory.unit)),
            ),
            stat_card(
                Lucide::Network,
                "Network I/O",
                format!("{} {} / {} {}", m.network.input, m.network.input_unit, m.network.output, m.network.output_unit),
                None,
            ),
            stat_card(
                Lucide::HardDrive,
                "Block I/O",
                format!("{} {} / {} {}", m.block_io.read, m.block_io.read_unit, m.block_io.write, m.block_io.write_unit),
                None,
            ),
        ];
        let stat_cols = if width >= 1280. { 4 } else if width >= 640. { 2 } else { 1 };
        let info_field = |title: &'static str, value: String| {
            div()
                .flex_1()
                .min_w_0()
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(muted).child(title))
                .child(div().mt_1().truncate().child(value))
        };
        let charts = vec![
            container_cpu_chart(data),
            container_memory_chart(data),
            container_block_chart(data),
            container_network_chart(data),
        ];

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(div().text_2xl().font_weight(FontWeight::BOLD).child("Container Monitoring"))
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
                    .child(div().mb_4().text_lg().font_weight(FontWeight::MEDIUM).child("Container Information"))
                    .child(
                        div()
                            .flex()
                            .gap_4()
                            .when(width < 768., |el| el.flex_col())
                            .child(info_field("Container ID", m.id.clone()))
                            .child(info_field("Name", m.name.clone())),
                    ),
            )
            .child(grid(charts, if width >= 1280. { 2 } else { 1 }))
            .into_any_element()
    }
}
