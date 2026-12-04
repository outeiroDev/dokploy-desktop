//! ≈ `free/container/show-free-container-monitoring.tsx` (`ContainerFreeMonitoring`).
//!
//! Historial con `application.readAppMonitoring` e mostras en directo polo WS
//! `/listen-docker-stats-monitoring` (unha cada 1,3 s, máximo 300 puntos).
//! Con `app_name = "dokploy"` o servidor manda as stats do host e engádense
//! as tarxetas de disco.

use dokploy_api::monitoring::units::{format_mb, parse_float};
use dokploy_api::routers::application;
use dokploy_api::schema::monitoring::{AppStats, StatsEntry, StatsSample};
use dokploy_api::wss::docker_stats;
use futures::StreamExt as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Value, json};

use super::docker_block_chart::docker_block_chart;
use super::docker_cpu_chart::docker_cpu_chart;
use super::docker_disk_chart::docker_disk_chart;
use super::docker_disk_usage_chart::DockerDiskUsageChart;
use super::docker_memory_chart::docker_memory_chart;
use super::docker_network_chart::docker_network_chart;
use crate::components::ui::card::{card, card_content, card_header, card_title};
use crate::components::ui::progress::progress;
use crate::globals::color;
use crate::utils::api;

const MAX_DATA_POINTS: usize = 300;
const LG: f32 = 1024.;

/// `String(value)` de JS: o texto tal cal, os números sen ".0".
pub fn js_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => "null".into(),
        other => other.to_string(),
    }
}

/// `+value`
pub fn number(value: Option<&Value>) -> f64 {
    match value {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(f64::NAN),
        _ => 0.,
    }
}

/// `Number(x.toFixed(2))`
pub fn round2(x: f64) -> f64 {
    (x * 100.).round() / 100.
}

/// `convertMemoryToBytes(memoryString)`: `"1.5GiB"` → bytes.
pub fn convert_memory_to_bytes(value: Option<&Value>) -> f64 {
    let Some(Value::String(s)) = value else { return 0. };
    let v = parse_float(s).unwrap_or(0.);
    let unit: String = s.chars().filter(|c| !c.is_ascii_digit() && *c != '.').collect();
    match unit.trim() {
        "KiB" => v * 1024.,
        "MiB" => v * 1024f64.powi(2),
        "GiB" => v * 1024f64.powi(3),
        "TiB" => v * 1024f64.powi(4),
        _ => v,
    }
}

/// `defaultData`
fn default_current() -> Current {
    let entry = |value: Value| StatsEntry { value, time: None };
    Current {
        cpu: entry(json!("0%")),
        memory: entry(json!({ "used": 0, "total": 0 })),
        block: entry(json!({ "readMb": 0, "writeMb": 0 })),
        network: entry(json!({ "inputMb": 0, "outputMb": 0 })),
        disk: entry(json!({ "diskTotal": 0, "diskUsage": 0, "diskUsedPercentage": 0, "diskFree": 0 })),
    }
}

#[derive(Clone)]
struct Current {
    cpu: StatsEntry,
    memory: StatsEntry,
    block: StatsEntry,
    network: StatsEntry,
    disk: StatsEntry,
}

pub struct ContainerFreeMonitoring {
    app_name: String,
    current: Current,
    accumulative: AppStats,
    disk_usage: Option<Entity<DockerDiskUsageChart>>,
    _load: Task<()>,
    _samples: Task<()>,
    _socket: Task<()>,
}

impl ContainerFreeMonitoring {
    /// `appType`: `"application" | "stack" | "docker-compose"`.
    pub fn new(
        app_name: String,
        app_type: &'static str,
        service_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // `api.application.readAppMonitoring.useQuery({ appName, serviceId })`
        let request = {
            let (app_name, service_id) = (app_name.clone(), service_id.clone());
            api::call(cx, move |c| async move {
                application::read_app_monitoring(&c, &app_name, service_id.as_deref()).await
            })
        };
        let load = cx.spawn(async move |this, cx| {
            let Ok(data) = request.await else { return };
            this.update(cx, |this, cx| {
                let last = |list: &[StatsEntry], current: &StatsEntry| list.last().unwrap_or(current).clone();
                this.current = Current {
                    cpu: last(&data.cpu, &this.current.cpu),
                    memory: last(&data.memory, &this.current.memory),
                    block: last(&data.block, &this.current.block),
                    network: last(&data.network, &this.current.network),
                    disk: last(&data.disk, &this.current.disk),
                };
                this.accumulative = data;
                cx.notify();
            })
            .ok();
        });

        // WebSocket: as mostras chegan por unha canle dende o fío de tokio.
        let (tx, mut rx) = futures::channel::mpsc::unbounded::<StatsSample>();
        let socket_request = {
            let (app_name, service_id) = (app_name.clone(), service_id.clone());
            api::call(cx, move |c| async move {
                docker_stats::listen(&c, &app_name, app_type, service_id.as_deref(), tx).await
            })
        };
        let samples = cx.spawn(async move |this, cx| {
            while let Some(sample) = rx.next().await {
                if this.update(cx, |this, cx| this.push_sample(sample, cx)).is_err() {
                    break;
                }
            }
        });
        // `ws.onclose`: `toast.error(e.reason)` se o servidor pechou cun motivo.
        let socket = cx.spawn_in(window, async move |_, cx| {
            if let Err(err) = socket_request.await {
                let message = format!("{err:#}");
                cx.update(|window, cx| window.push_notification(Notification::error(message), cx))
                    .ok();
            }
        });

        let disk_usage = (app_name == "dokploy").then(|| cx.new(DockerDiskUsageChart::new));

        Self {
            app_name,
            current: default_current(),
            accumulative: AppStats::default(),
            disk_usage,
            _load: load,
            _samples: samples,
            _socket: socket,
        }
    }

    fn push_sample(&mut self, sample: StatsSample, cx: &mut Context<Self>) {
        let c = &self.current;
        self.current = Current {
            cpu: sample.cpu.unwrap_or_else(|| c.cpu.clone()),
            memory: sample.memory.unwrap_or_else(|| c.memory.clone()),
            block: sample.block.unwrap_or_else(|| c.block.clone()),
            network: sample.network.unwrap_or_else(|| c.network.clone()),
            disk: sample.disk.unwrap_or_else(|| c.disk.clone()),
        };
        let push = |list: &mut Vec<StatsEntry>, entry: &StatsEntry| {
            list.push(entry.clone());
            if list.len() > MAX_DATA_POINTS {
                let excess = list.len() - MAX_DATA_POINTS;
                list.drain(..excess);
            }
        };
        let (a, c) = (&mut self.accumulative, &self.current);
        push(&mut a.cpu, &c.cpu);
        push(&mut a.memory, &c.memory);
        push(&mut a.block, &c.block);
        push(&mut a.network, &c.network);
        push(&mut a.disk, &c.disk);
        cx.notify();
    }
}

/// `<Card className="bg-background">` co título e o contido.
fn stat_card(title: &'static str, content: impl IntoElement) -> Div {
    card()
        .flex_1()
        .min_w_0()
        .bg(color::background())
        // `CardHeader className="flex flex-row items-center justify-between space-y-0 pb-2"`
        .child(
            card_header()
                .flex_row()
                .items_center()
                .justify_between()
                .pb_2()
                .child(card_title(title).text_sm()),
        )
        .child(card_content().child(content))
}

fn used_label(text: String) -> Div {
    div().text_sm().text_color(color::muted_foreground()).child(text)
}

impl Render for ContainerFreeMonitoring {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let c = &self.current;
        let a = &self.accumulative;
        let is_dokploy = self.app_name == "dokploy";

        // CPU
        let cpu_value = js_string(&c.cpu.value);
        let cpu_percent = parse_float(&cpu_value.replace('%', "")).map_or(0., |v| v.trunc());
        let cpu = stat_card(
            "CPU Usage",
            div()
                .flex()
                .flex_col()
                .gap_2()
                .w_full()
                .child(used_label(format!("Used: {cpu_value}")))
                .child(progress(cpu_percent as f32))
                .child(docker_cpu_chart(&a.cpu)),
        );

        // Memoria
        let used = c.memory.value.get("used");
        let total = c.memory.value.get("total");
        let total_bytes = convert_memory_to_bytes(total);
        let memory = stat_card(
            "Memory Usage",
            div()
                .flex()
                .flex_col()
                .gap_2()
                .w_full()
                .child(used_label(format!(
                    "Used:  {} / Limit: {} ",
                    used.map_or("undefined".into(), js_string),
                    total.map_or("undefined".into(), js_string)
                )))
                .child(progress((convert_memory_to_bytes(used) / total_bytes * 100.) as f32))
                .child(docker_memory_chart(&a.memory, total_bytes / 1024f64.powi(3))),
        );

        // Disco (só "dokploy")
        let disk = is_dokploy.then(|| {
            let v = &c.disk.value;
            let field = |k: &str| v.get(k).map_or("undefined".into(), js_string);
            stat_card(
                "Disk Space",
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .w_full()
                    .child(used_label(format!(
                        "Used:  {} GB / Limit: {} GB",
                        field("diskUsage"),
                        field("diskTotal")
                    )))
                    .child(progress(number(v.get("diskUsedPercentage")) as f32))
                    .child(docker_disk_chart(&a.disk, number(v.get("diskTotal")))),
            )
        });
        let disk_usage = self
            .disk_usage
            .clone()
            .map(|chart| stat_card("Docker Disk Usage", chart));

        // Block I/O
        let null = Value::Null;
        let b = &c.block.value;
        let block = stat_card(
            "Block I/O",
            div()
                .flex()
                .flex_col()
                .gap_2()
                .w_full()
                .child(used_label(format!(
                    "Read: {} / Write: {}",
                    format_mb(b.get("readMb").unwrap_or(&null)),
                    format_mb(b.get("writeMb").unwrap_or(&null))
                )))
                .child(docker_block_chart(&a.block)),
        );

        // Network I/O
        let n = &c.network.value;
        let network = stat_card(
            "Network I/O",
            div()
                .flex()
                .flex_col()
                .gap_2()
                .w_full()
                .child(used_label(format!(
                    "In: {} / Out: {}",
                    format_mb(n.get("inputMb").unwrap_or(&null)),
                    format_mb(n.get("outputMb").unwrap_or(&null))
                )))
                .child(docker_network_chart(&a.network)),
        );

        // `grid grid-cols-1 gap-6 lg:grid-cols-2`
        let cards: Vec<Div> = [Some(cpu), Some(memory), disk, disk_usage, Some(block), Some(network)]
            .into_iter()
            .flatten()
            .collect();
        let cols = if f32::from(window.viewport_size().width) >= LG { 2 } else { 1 };
        let mut rows = Vec::new();
        let mut cards = cards.into_iter().peekable();
        while cards.peek().is_some() {
            let row: Vec<Div> = cards.by_ref().take(cols).collect();
            let missing = cols - row.len();
            rows.push(
                div()
                    .flex()
                    .gap_6()
                    .children(row)
                    .when(missing > 0, |el| el.child(div().flex_1().min_w_0())),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap_4()
            .rounded_xl()
            .bg(color::background())
            .child(
                div().flex().items_center().justify_between().child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_2xl()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("Monitoring"),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(color::muted_foreground())
                                .child("Watch the usage of your server in the current app"),
                        ),
                ),
            )
            .child(div().flex().flex_col().gap_6().children(rows))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    // Sen `use super::*`: traería a macro `test` de GPUI.
    use super::{convert_memory_to_bytes, js_string, round2};

    #[test]
    fn memory_and_js_helpers() {
        assert_eq!(convert_memory_to_bytes(Some(&json!("1GiB"))), 1024f64.powi(3));
        assert_eq!(convert_memory_to_bytes(Some(&json!("512MiB"))), 512. * 1024f64.powi(2));
        assert_eq!(convert_memory_to_bytes(Some(&json!(5))), 0.);
        assert_eq!(js_string(&json!(120.45)), "120.45");
        assert_eq!(js_string(&json!(3)), "3");
        assert_eq!(js_string(&json!("1.2GiB")), "1.2GiB");
        assert_eq!(round2(1.23456), 1.23);
    }
}
