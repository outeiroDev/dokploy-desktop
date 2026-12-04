//! ≈ `components/dashboard/docker/health/show-health.tsx`: diagnóstico do servidor
//! (inotify, disco, pool de redes de Docker, erros do daemon) e "Download report".

use chrono::{Local, TimeZone, Utc};
use dokploy_api::routers::docker;
use dokploy_api::schema::docker::ServerHealth;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::shared::dialog_action;
use crate::components::ui::badge::{Variant as Badge, badge};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::dashboard::docker::ui::select::{SelectOption, select};
use crate::components::dashboard::docker::ui::table::{self, Column, Width};
use crate::components::dashboard::docker::ui::card;
use crate::globals::{color, radius};
use crate::utils::api;

const SINCE_HOURS_OPTIONS: [(u32, &str); 4] =
    [(1, "Last hour"), (6, "Last 6 hours"), (24, "Last 24 hours"), (168, "Last 7 days")];

fn bytes_to_gb(bytes: f64) -> String {
    format!("{:.1}", bytes / 1024f64.powi(3))
}

fn nano_cpus_to_cores(n: f64) -> String {
    format!("{:.2}", n / 1e9)
}

fn pct(used: f64, total: f64) -> f64 {
    (used / if total == 0. { 1. } else { total } * 100.).round().min(100.)
}

/// `toLocaleString()` en-US: separador de miles.
fn grouped(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn local(epoch: i64) -> String {
    Local
        .timestamp_opt(epoch, 0)
        .single()
        .map_or_else(String::new, |t| t.format("%d/%m/%Y, %H:%M:%S").to_string())
}

pub struct ShowHealth {
    server_id: Option<String>,
    since_hours: u32,
    health: Option<ServerHealth>,
    fetching: bool,
    fetched: bool,
}

impl ShowHealth {
    pub fn new(server_id: Option<String>, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            server_id,
            since_hours: 24,
            health: None,
            fetching: false,
            fetched: false,
        };
        // "Runs automatically when you open this tab".
        this.check(cx);
        this
    }

    fn check(&mut self, cx: &mut Context<Self>) {
        self.fetching = true;
        let (server, hours) = (self.server_id.clone(), self.since_hours);
        let request = api::call(cx, move |c| async move { docker::get_server_health(&c, server.as_deref(), hours).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.fetching = false;
                this.fetched = true;
                this.health = Some(result.unwrap_or_else(|err| ServerHealth {
                    error: Some(format!("{err:#}")),
                    ..Default::default()
                }));
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn window_label(&self) -> &'static str {
        SINCE_HOURS_OPTIONS
            .iter()
            .find(|(v, _)| *v == self.since_hours)
            .map_or("", |(_, l)| l)
    }

    fn daemon_errors_text(h: &ServerHealth) -> String {
        let window = h
            .daemon_logs_window
            .as_ref()
            .map(|w| format!("Logs from {} to {}", local(w.from_epoch), local(w.to_epoch)));
        let errors = if h.daemon_errors.is_empty() {
            "(no daemon errors matched in this window)".to_string()
        } else {
            h.daemon_errors.join("\n")
        };
        window.into_iter().chain([errors]).collect::<Vec<_>>().join("\n\n")
    }

    /// `buildHealthReport()`: o mesmo markdown que descarga Dokploy.
    fn report(&self, h: &ServerHealth) -> String {
        let mut l = vec![
            "# Dokploy server health report".to_string(),
            format!("Generated: {}", Local::now().format("%d/%m/%Y, %H:%M:%S")),
            format!("Window: {}", self.window_label()),
            String::new(),
            "## Containers & services".into(),
            format!("Containers: {}", h.containers.container_count),
            format!("Swarm services: {}", h.containers.service_count),
            String::new(),
            "## Host resources".into(),
            format!(
                "Memory: {} / {} GB",
                bytes_to_gb(h.resources.mem_used_bytes),
                bytes_to_gb(h.resources.mem_total_bytes)
            ),
            format!("CPU cores: {}", h.resources.cpu_count),
            String::new(),
            "## Disk (/)".into(),
            format!("{} / {} GB", bytes_to_gb(h.disk.used_bytes), bytes_to_gb(h.disk.total_bytes)),
            String::new(),
            "## Inotify".into(),
            format!("max_user_instances: {} / {}", h.inotify.current_instances, h.inotify.max_instances),
            format!("max_user_watches: {}", h.inotify.max_watches),
            format!("max_queued_events: {}", h.inotify.max_queued_events),
            format!("Persisted in sysctl: {}", if h.inotify.persisted { "yes" } else { "no" }),
            String::new(),
            "## Docker networks".into(),
            format!("Total networks: {}", h.docker_networks.count),
        ];
        if let Some(pools) = &h.docker_networks.address_pools {
            l.push(format!("default-address-pools: {pools}"));
        }
        if let Some(err) = &h.docker_networks.usage_error {
            l.push(format!("Could not read network IP usage: {err}"));
        } else if !h.docker_networks.usage.is_empty() {
            l.push(String::new());
            l.push("| Network | Driver | Subnet | IPs in use | Capacity | Usage |".into());
            l.push("|---|---|---|---|---|---|".into());
            for n in &h.docker_networks.usage {
                l.push(format!(
                    "| {} | {} | {} | {} | {} | {}% |",
                    n.name,
                    n.driver,
                    n.subnet.as_deref().unwrap_or("auto"),
                    n.containers_in_use,
                    n.capacity.map_or("—".into(), |c| c.to_string()),
                    n.percent_used.map_or("—".into(), |p| p.to_string()),
                ));
            }
        }
        l.push(String::new());
        if let Some(r) = &h.reservation {
            l.push("## Memory/CPU reservation".into());
            l.push(format!("Reserved memory: {} GB", bytes_to_gb(r.memory_reserved_bytes)));
            l.push(format!("Reserved CPU: {} cores", nano_cpus_to_cores(r.cpu_reserved_nano_cpus)));
            l.push(format!("Across {} Application services", r.app_count));
            if r.unsupported_compose_count > 0 {
                l.push(format!(
                    "{} Compose service(s) not included (not tracked per-service)",
                    r.unsupported_compose_count
                ));
            }
            l.push(String::new());
        }
        l.push("## Docker daemon errors (raw)".into());
        l.push("```".into());
        l.push(Self::daemon_errors_text(h));
        l.push("```".into());
        l.join("\n")
    }

    /// Garda o informe en `~/Downloads` (o equivalente ao `a.download` do navegador).
    fn download(&self, window: &mut Window, cx: &mut App) {
        let Some(h) = &self.health else { return };
        let name = format!(
            "dokploy-health-report-{}.md",
            Utc::now().format("%Y-%m-%dT%H-%M-%S-%3fZ")
        );
        let dir = std::env::var_os("XDG_DOWNLOAD_DIR")
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join("Downloads")))
            .unwrap_or_else(std::env::temp_dir);
        let path = dir.join(name);
        let result = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, self.report(h)));
        match result {
            Ok(()) => dialog_action::success(window, cx, format!("Report saved to {}", path.display())),
            Err(err) => dialog_action::error(window, cx, "Error saving report", err.to_string()),
        }
    }
}

fn progress(value: f64) -> Div {
    // `<Progress className="h-2">`: `bg-primary/20` + indicador `bg-primary`.
    div()
        .mt_1()
        .h_2()
        .w_full()
        .rounded_full()
        .overflow_hidden()
        .bg(color::alpha(color::primary(), 0.2))
        .child(div().h_full().w(relative((value / 100.) as f32)).bg(color::primary()))
}

fn stat(lucide: Lucide, title: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .mb_2()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .child(icon(lucide).text_color(color::muted_foreground()))
        .child(title)
}

fn error_box(text: String) -> Div {
    div()
        .p_3()
        .rounded(radius::lg())
        .border_1()
        .border_color(color::alpha(color::destructive(), 0.3))
        .bg(color::alpha(color::destructive(), 0.1))
        .text_sm()
        .text_color(color::destructive())
        .child(text)
}

const USAGE_COLUMNS: [Column; 5] = [
    Column::plain("Network", Width::Flex(1.4)),
    Column::plain("Driver", Width::Flex(0.8)),
    Column::plain("Subnet", Width::Flex(1.)),
    Column::plain("IPs in use", Width::Flex(0.8)),
    Column::plain("Usage", Width::Fixed(100.)),
];

impl Render for ShowHealth {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = f32::from(window.viewport_size().width);
        let options = SINCE_HOURS_OPTIONS
            .iter()
            .map(|(v, l)| SelectOption::new(v.to_string(), *l))
            .collect();
        let this = cx.entity().downgrade();
        let healthy = self.health.as_ref().filter(|h| h.error.is_none());

        let toolbar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().text_lg().font_weight(FontWeight::MEDIUM).child("Server diagnostics"))
                    .child(div().max_w(px(576.)).text_sm().text_color(color::muted_foreground()).child(
                        "Runs a read-only check over SSH (inotify limits, disk, Docker network pool, daemon errors). Runs automatically when you open this tab — click Re-check to refresh.",
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(select("since-hours", px(160.), options, &self.since_hours.to_string(), {
                        let this = this.clone();
                        move |value, _, cx| {
                            let hours = value.parse().unwrap_or(24);
                            this.update(cx, |this, cx| {
                                this.since_hours = hours;
                                this.check(cx);
                            })
                            .ok();
                        }
                    }))
                    .child(
                        Button::new("recheck")
                            .disabled(self.fetching)
                            .on_click(cx.listener(|this, _, _, cx| this.check(cx)))
                            .child(icon(if self.fetching { Lucide::LoaderCircle } else { Lucide::RefreshCw }).mr_2())
                            .child(if self.fetched { "Re-check" } else { "Check server health" }),
                    )
                    .when(healthy.is_some(), |el| {
                        el.child(
                            Button::new("download-report")
                                .variant(Variant::Outline)
                                .on_click(cx.listener(|this, _, window, cx| this.download(window, cx)))
                                .child(icon(Lucide::Download).mr_2())
                                .child("Download report"),
                        )
                    }),
            );

        let mut body = div().flex().flex_col().gap_4().child(toolbar);

        if self.fetching && self.health.is_none() {
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .py_12()
                    .rounded(radius::xl())
                    .border_1()
                    .border_dashed()
                    .border_color(color::border())
                    .text_color(color::muted_foreground())
                    .child(icon(Lucide::LoaderCircle).size_8())
                    .child("Checking server health…"),
            );
        }
        if let Some(err) = self.health.as_ref().and_then(|h| h.error.clone()) {
            body = body.child(error_box(format!("Couldn't read server health: {err}")));
        }

        if let Some(h) = healthy {
            let mem_pct = pct(h.resources.mem_used_bytes, h.resources.mem_total_bytes);
            let disk_pct = pct(h.disk.used_bytes, h.disk.total_bytes);
            let inotify_pct = pct(h.inotify.current_instances as f64, h.inotify.max_instances as f64);
            let mut cards: Vec<AnyElement> = vec![
                card::card()
                    .p_4()
                    .child(stat(Lucide::Server, "Containers & services"))
                    .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).child(h.containers.container_count.to_string()))
                    .child(div().text_xs().text_color(color::muted_foreground()).child(format!(
                        "containers · {} swarm services",
                        h.containers.service_count
                    )))
                    .into_any_element(),
                card::card()
                    .p_4()
                    .child(stat(Lucide::Cpu, "Host resources"))
                    .child(format!(
                        "Memory: {} / {} GB",
                        bytes_to_gb(h.resources.mem_used_bytes),
                        bytes_to_gb(h.resources.mem_total_bytes)
                    ))
                    .child(progress(mem_pct))
                    .child(div().mt_2().text_xs().text_color(color::muted_foreground()).child(format!(
                        "{} CPU cores",
                        h.resources.cpu_count
                    )))
                    .into_any_element(),
                card::card()
                    .p_4()
                    .child(stat(Lucide::HardDrive, "Disk (/)"))
                    .child(format!("{} / {} GB", bytes_to_gb(h.disk.used_bytes), bytes_to_gb(h.disk.total_bytes)))
                    .child(progress(disk_pct))
                    .into_any_element(),
                card::card()
                    .p_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(stat(Lucide::TriangleAlert, "Inotify"))
                            .child(badge(
                                if h.inotify.persisted { Badge::Default } else { Badge::Secondary },
                                if h.inotify.persisted { "persisted" } else { "runtime only" },
                            )),
                    )
                    .child(format!(
                        "max_user_instances: {} / {} ({}%)",
                        h.inotify.current_instances,
                        grouped(h.inotify.max_instances),
                        inotify_pct
                    ))
                    .child(progress(inotify_pct))
                    .child(div().mt_2().text_xs().text_color(color::muted_foreground()).child(format!(
                        "max_user_watches: {} · max_queued_events: {}",
                        grouped(h.inotify.max_watches),
                        grouped(h.inotify.max_queued_events)
                    )))
                    .into_any_element(),
                card::card()
                    .p_4()
                    .child(stat(Lucide::Network, "Docker networks"))
                    .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).child(h.docker_networks.count.to_string()))
                    .child(div().text_xs().text_color(color::muted_foreground()).child(format!(
                        "The default Docker address pool is exhausted around ~30 networks unless default-address-pools is configured in /etc/docker/daemon.json.{}",
                        if h.docker_networks.address_pools.is_some() { " Custom pool detected on this server." } else { "" }
                    )))
                    .into_any_element(),
            ];
            if let Some(r) = &h.reservation {
                cards.push(
                    card::card()
                        .p_4()
                        .child(stat(Lucide::Cpu, "Memory/CPU reservation"))
                        .child(format!(
                            "{} GB reserved · {} CPUs reserved",
                            bytes_to_gb(r.memory_reserved_bytes),
                            nano_cpus_to_cores(r.cpu_reserved_nano_cpus)
                        ))
                        .child(div().mt_2().text_xs().text_color(color::muted_foreground()).child(format!(
                            "Across {} Application services.{}",
                            r.app_count,
                            if r.unsupported_compose_count > 0 {
                                format!(
                                    " {} Compose service(s) on this server aren't included — reservations aren't tracked per-service for Compose.",
                                    r.unsupported_compose_count
                                )
                            } else {
                                String::new()
                            }
                        )))
                        .into_any_element(),
                );
            }
            // `grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4`
            let cols = if width >= 1024. { 3 } else if width >= 768. { 2 } else { 1 };
            let mut grid = div().flex().flex_col().gap_4().when(self.fetching, |el| el.opacity(0.5));
            let mut it = cards.into_iter().peekable();
            while it.peek().is_some() {
                let mut row: Vec<AnyElement> = it.by_ref().take(cols).collect();
                while row.len() < cols {
                    row.push(div().into_any_element());
                }
                grid = grid.child(div().flex().gap_4().children(row.into_iter().map(|c| div().flex_1().min_w_0().child(c))));
            }
            body = body.child(grid);

            if !h.docker_networks.usage.is_empty() || h.docker_networks.usage_error.is_some() {
                let usage = if let Some(err) = &h.docker_networks.usage_error {
                    error_box(format!("Couldn't read network IP usage: {err}")).into_any_element()
                } else {
                    let count = h.docker_networks.usage.len();
                    let rows = h
                        .docker_networks
                        .usage
                        .iter()
                        .enumerate()
                        .map(|(i, n)| {
                            let usage = match n.percent_used {
                                Some(p) => badge(
                                    if p >= 90. { Badge::Red } else if p >= 70. { Badge::Yellow } else { Badge::Green },
                                    format!("{p}%"),
                                )
                                .into_any_element(),
                                None => div().text_xs().text_color(color::muted_foreground()).child("—").into_any_element(),
                            };
                            table::row(
                                ("net-usage", i),
                                &USAGE_COLUMNS,
                                vec![
                                    div().font_weight(FontWeight::MEDIUM).child(n.name.clone()).into_any_element(),
                                    div().text_color(color::muted_foreground()).child(n.driver.clone()).into_any_element(),
                                    div()
                                        .text_color(color::muted_foreground())
                                        .child(n.subnet.clone().unwrap_or("Auto".into()))
                                        .into_any_element(),
                                    div()
                                        .text_color(color::muted_foreground())
                                        .child(match n.capacity {
                                            Some(c) => format!("{} / {c}", n.containers_in_use),
                                            None => n.containers_in_use.to_string(),
                                        })
                                        .into_any_element(),
                                    usage,
                                ],
                                i + 1 == count,
                            )
                            .into_any_element()
                        })
                        .collect();
                    table::table(table::header(&USAGE_COLUMNS, |_, _, _| {}), rows)
                        .rounded(radius::lg())
                        .into_any_element()
                };
                body = body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(stat(Lucide::Network, "Network IP usage").mb_0())
                        .child(div().text_xs().text_color(color::muted_foreground()).child(
                            "IPs assigned to containers vs. the subnet's usable capacity, per network — including reserved networks like dokploy-network. A network stuck near 100% blocks new containers from starting even when the host has plenty of other resources free.",
                        ))
                        .child(usage),
                );
            }

            let mono = cx.theme().mono_font_family.clone();
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(format!("Docker daemon errors ({})", self.window_label().to_lowercase())),
                    )
                    .child(
                        div()
                            .id("daemon-errors")
                            .h_64()
                            .overflow_y_scroll()
                            .p_3()
                            .rounded(radius::lg())
                            .border_1()
                            .border_color(color::border())
                            .bg(color::card())
                            .font_family(mono)
                            .text_xs()
                            .text_color(color::muted_foreground())
                            .child(Self::daemon_errors_text(h)),
                    ),
            );
        }

        card::outer().child(card::inner().p_6().child(body))
    }
}
