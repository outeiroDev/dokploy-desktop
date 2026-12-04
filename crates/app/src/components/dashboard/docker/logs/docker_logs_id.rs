//! ≈ `components/dashboard/docker/logs/docker-logs-id.tsx`: logs en vivo dun contedor
//! polo WebSocket `/docker-container-logs`, con filtros (liñas, desde, tipo, busca),
//! pausa, copiar e descargar.
//!
//! Pendente: `AnalyzeLogs` (IA) e o número de liñas personalizado de `LineCountFilter`.

use std::time::Duration;

use dokploy_api::routers::docker;
use dokploy_api::wss::docker_container_logs::{self, LogsQuery};
use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::terminal_line::LogList;
use super::utils::{LogLine, LogType, get_log_type, parse_logs};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::select::{Select, SelectEvent};
use crate::components::ui::{dropdown_menu, switch};
use crate::globals::{color, radius};
use crate::utils::api;

/// `PLACEHOLDER_CONTAINER_ID`
pub const PLACEHOLDER_CONTAINER_ID: &str = "select-a-container";

const LINE_COUNTS: [(&str, &str); 5] = [
    ("100", "100 lines"),
    ("300", "300 lines"),
    ("500", "500 lines"),
    ("1000", "1000 lines"),
    ("5000", "5000 lines"),
];

const TIME_RANGES: [(&str, &str); 6] = [
    ("all", "All time"),
    ("1h", "Last hour"),
    ("6h", "Last 6 hours"),
    ("24h", "Last 24 hours"),
    ("168h", "Last 7 days"),
    ("720h", "Last 30 days"),
];

pub struct DockerLogsId {
    container_id: Option<String>,
    server_id: Option<String>,
    /// `native` ou `swarm`
    run_type: &'static str,
    service_id: Option<String>,
    config_name: Option<String>,
    raw_logs: String,
    lines: Entity<Select>,
    since: Entity<Select>,
    search: Entity<InputState>,
    show_timestamp: bool,
    type_filter: Vec<&'static str>,
    type_open: bool,
    type_closed_at: Option<std::time::Instant>,
    paused: bool,
    buffer: Vec<String>,
    loading: bool,
    copied: bool,
    list: LogList,
    _stream: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl DockerLogsId {
    pub fn new(
        server_id: Option<String>,
        run_type: &'static str,
        service_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let lines = cx.new(|_| Select::new("100", 150.).options(LINE_COUNTS));
        let since = cx.new(|_| Select::new("all", 160.).options(TIME_RANGES));
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search logs..."));
        let subs = vec![
            cx.subscribe(&lines, |this, _, _: &SelectEvent, cx| this.connect(cx)),
            cx.subscribe(&since, |this, _, _: &SelectEvent, cx| this.connect(cx)),
            cx.subscribe(&search, |this, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    this.connect(cx);
                }
            }),
        ];
        Self {
            container_id: None,
            server_id: server_id.filter(|s| !s.is_empty()),
            run_type,
            service_id,
            config_name: None,
            raw_logs: String::new(),
            lines,
            since,
            search,
            show_timestamp: true,
            type_filter: Vec::new(),
            type_open: false,
            type_closed_at: None,
            paused: false,
            buffer: Vec::new(),
            loading: false,
            copied: false,
            list: LogList::default(),
            _stream: None,
            _subs: subs,
        }
    }

    fn has_container(&self) -> bool {
        self.container_id.as_deref().is_some_and(|c| c != PLACEHOLDER_CONTAINER_ID)
    }

    /// Cambia de contedor (ou de modo native/swarm) e volve conectar.
    pub fn set_container(&mut self, container_id: Option<String>, run_type: &'static str, cx: &mut Context<Self>) {
        if self.container_id == container_id && self.run_type == run_type {
            return;
        }
        self.container_id = container_id;
        self.run_type = run_type;
        self.config_name = None;
        if let Some(id) = self.container_id.clone().filter(|_| self.has_container()) {
            // `docker.getConfig` (para o nome do ficheiro ao descargar).
            let server = self.server_id.clone();
            let request = api::call(cx, move |c| async move { docker::get_config(&c, &id, server.as_deref()).await });
            cx.spawn(async move |this, cx| {
                if let Ok(config) = request.await {
                    this.update(cx, |this, _| {
                        this.config_name = config.get("Name").and_then(|v| v.as_str()).map(str::to_string);
                    })
                    .ok();
                }
            })
            .detach();
        }
        self.connect(cx);
    }

    fn tail(&self, cx: &App) -> usize {
        self.lines.read(cx).value().parse().unwrap_or(100)
    }

    /// `setRawLogs(prev + chunk)` mantendo só as últimas `lines` liñas.
    fn append(&mut self, chunk: &str, cx: &App) {
        self.raw_logs.push_str(chunk);
        let tail = self.tail(cx);
        let count = self.raw_logs.split('\n').count();
        if count > tail {
            let keep: Vec<&str> = self.raw_logs.split('\n').skip(count - tail).collect();
            self.raw_logs = keep.join("\n");
        }
    }

    /// O `useEffect` que abre o WebSocket cando cambian contedor, liñas, desde ou busca.
    fn connect(&mut self, cx: &mut Context<Self>) {
        self.raw_logs.clear();
        self.buffer.clear();
        self.paused = false;
        self._stream = None;
        let Some(container_id) = self.container_id.clone().filter(|_| self.has_container()) else {
            self.loading = false;
            cx.notify();
            return;
        };
        self.loading = true;
        cx.notify();

        let tail = self.tail(cx) as u32;
        let since = self.since.read(cx).value().to_string();
        let search = self.search.read(cx).value().to_string();
        let (run_type, server_id, service_id) = (self.run_type, self.server_id.clone(), self.service_id.clone());
        let (tx, mut rx) = mpsc::unbounded::<String>();
        let reader = api::call(cx, move |c| async move {
            let query = LogsQuery {
                container_id: &container_id,
                tail,
                since: &since,
                search: &search,
                run_type,
                server_id: server_id.as_deref(),
                service_id: service_id.as_deref(),
            };
            docker_container_logs::listen(&c, &query, tx).await
        });
        drop(reader);

        self._stream = Some(cx.spawn(async move |this, cx| {
            // "Wait 2 seconds for data before showing No logs found"
            let timeout = this.clone();
            cx.spawn(async move |cx| {
                cx.background_executor().timer(Duration::from_secs(2)).await;
                timeout
                    .update(cx, |this, cx| {
                        this.loading = false;
                        cx.notify();
                    })
                    .ok();
            })
            .detach();
            while let Some(chunk) = rx.next().await {
                let alive = this.update(cx, |this, cx| {
                    if this.paused {
                        this.buffer.push(chunk);
                    } else {
                        this.append(&chunk, cx);
                    }
                    this.loading = false;
                    cx.notify();
                });
                if alive.is_err() {
                    return;
                }
            }
            this.update(cx, |this, cx| {
                this.loading = false;
                cx.notify();
            })
            .ok();
        }));
    }

    /// `filteredLogs`
    fn filtered(&self) -> Vec<LogLine> {
        parse_logs(&self.raw_logs)
            .into_iter()
            .filter(|l| self.type_filter.is_empty() || self.type_filter.contains(&get_log_type(&l.message).as_str()))
            .collect()
    }

    fn pause_resume(&mut self, cx: &mut Context<Self>) {
        if self.paused && !self.buffer.is_empty() {
            let buffered = std::mem::take(&mut self.buffer).join("");
            self.append(&buffered, cx);
        }
        self.paused = !self.paused;
        cx.notify();
    }

    fn content(&self, with_timestamp: bool) -> String {
        self.filtered()
            .iter()
            .map(|l| {
                let ts = l
                    .timestamp
                    .map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
                    .unwrap_or_else(|| "No timestamp".into());
                if with_timestamp { format!("{ts} {}", l.message) } else { l.message.clone() }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(self.content(self.show_timestamp)));
        self.copied = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            this.update(cx, |this, cx| {
                this.copied = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `handleDownload`: `<app>-<yyyymmdd>_<hhmmss>.log.txt`.
    fn download(&mut self, cx: &mut Context<Self>) {
        let app = self
            .config_name
            .as_deref()
            .map(|n| n.replacen('/', "", 1))
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "app".into());
        let now = chrono::Utc::now();
        let name = format!("{app}-{}.log.txt", now.format("%Y%m%d_%H%M%S"));
        let content = self.content(true);
        let dir = dirs_download();
        let receiver = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn(async move |_, _| {
            if let Ok(Ok(Some(path))) = receiver.await {
                let _ = std::fs::write(path, content);
            }
        })
        .detach();
    }

    fn type_filter_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let selected: Vec<&str> = self.type_filter.clone();
        let trigger = div()
            .id("log-type-filter")
            .flex()
            .items_center()
            .gap_2()
            .h_9()
            .px_3()
            .rounded(radius::lg())
            .border_1()
            .border_dashed()
            .border_color(color::input())
            .bg(color::input())
            .text_sm()
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                let just_closed = this.type_closed_at.is_some_and(|t| t.elapsed() < Duration::from_millis(200));
                this.type_open = !this.type_open && !just_closed;
                cx.notify();
            }))
            .child("Log type")
            .child(crate::components::ui::separator::vertical().h_4())
            .when(selected.is_empty(), |el| el.child(badge(BadgeVariant::Blank, "All")))
            .when(selected.len() > 2, |el| {
                el.child(badge(BadgeVariant::Blank, format!("{} selected", selected.len())))
            })
            .when(!selected.is_empty() && selected.len() <= 2, |el| {
                el.children(LogType::ALL.iter().filter(|(_, v)| selected.contains(v)).map(|(label, _)| {
                    badge(BadgeVariant::Blank, *label)
                }))
            });
        let menu = self.type_open.then(|| {
            let items = LogType::ALL.iter().enumerate().map(|(i, (label, value))| {
                let checked = self.type_filter.contains(value);
                let value: &'static str = value;
                dropdown_menu::item(("log-type", i))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(pos) = this.type_filter.iter().position(|v| *v == value) {
                            this.type_filter.remove(pos);
                        } else {
                            this.type_filter.push(value);
                        }
                        cx.notify();
                    }))
                    .child(
                        div()
                            .size_4()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_sm()
                            .border_1()
                            .border_color(color::primary())
                            .when(checked, |el| el.bg(color::primary()))
                            .when(checked, |el| el.child(icon(Lucide::Check).size_3().text_color(color::primary_foreground()))),
                    )
                    .child(*label)
            });
            let content = dropdown_menu::content()
                .id("log-type-menu")
                .w(px(200.))
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.type_open = false;
                    this.type_closed_at = Some(std::time::Instant::now());
                    cx.notify();
                }))
                .children(items)
                .when(!self.type_filter.is_empty(), |el| {
                    el.child(
                        dropdown_menu::item("log-type-clear")
                            .justify_center()
                            .border_t_1()
                            .border_color(color::border())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.type_filter.clear();
                                cx.notify();
                            }))
                            .child("Clear filters"),
                    )
                });
            dropdown_menu::popover_below(false, content)
        });
        div().relative().child(trigger).children(menu)
    }
}

fn dirs_download() -> std::path::PathBuf {
    std::env::var_os("HOME")
        .map(|h| std::path::PathBuf::from(h).join("Downloads"))
        .filter(|p| p.is_dir())
        .unwrap_or_else(std::env::temp_dir)
}

impl Render for DockerLogsId {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let logs = self.filtered();
        let count = logs.len();
        let search = self.search.read(cx).value().to_string();
        let empty = div().flex().size_full().items_center().justify_center().text_color(color::muted_foreground());
        let empty = if self.loading {
            empty.child(icon(Lucide::LoaderCircle).size_6())
        } else if self.has_container() {
            empty.child("No logs found")
        } else {
            empty.px_8().text_center().text_sm().child(
                "Select a container above to view its logs. If none are listed, make sure the service is deployed and running.",
            )
        };
        // `h-[50vh] sm:h-[720px]`
        let height = px(720.).min(window.viewport_size().height * 0.8);
        let paused = self.paused;
        let buffered = self.buffer.len();

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_4()
                            .child(self.lines.clone())
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(self.since.clone())
                                    .child(switch::switch(
                                        "show-timestamps",
                                        self.show_timestamp,
                                        false,
                                        cx.listener(|this, _, _, cx| {
                                            this.show_timestamp = !this.show_timestamp;
                                            cx.notify();
                                        }),
                                    ))
                                    .child(div().text_sm().child("Show timestamps")),
                            )
                            .child(self.type_filter_button(cx))
                            .child(
                                Input::new(&self.search)
                                    .h_9()
                                    .w(px(220.))
                                    .rounded(radius::lg())
                                    .border_color(color::input())
                                    .bg(color::alpha(color::input(), 0.3))
                                    .text_sm(),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new("logs-pause")
                                    .variant(Variant::Outline)
                                    .size(Size::Sm)
                                    .on_click(cx.listener(|this, _, _, cx| this.pause_resume(cx)))
                                    .child(icon(if paused { Lucide::Play } else { Lucide::Pause }))
                                    .child(if paused { "Resume" } else { "Pause" }),
                            )
                            .child(
                                Button::new("logs-copy")
                                    .variant(Variant::Outline)
                                    .size(Size::Sm)
                                    .disabled(count == 0)
                                    .on_click(cx.listener(|this, _, _, cx| this.copy(cx)))
                                    .child(icon(if self.copied { Lucide::Check } else { Lucide::Copy }))
                                    .child(if self.copied { "Copied" } else { "Copy" }),
                            )
                            .child(
                                Button::new("logs-download")
                                    .variant(Variant::Outline)
                                    .size(Size::Sm)
                                    .disabled(count == 0 || self.config_name.is_none())
                                    .on_click(cx.listener(|this, _, _, cx| this.download(cx)))
                                    .child(icon(Lucide::Download))
                                    .child("Download logs"),
                            ),
                    ),
            )
            .when(paused, |el| {
                el.child(alert_block(
                    AlertType::Warning,
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(icon(Lucide::Pause))
                        .child("Logs paused")
                        .when(buffered > 0, |el| {
                            el.child(
                                div()
                                    .ml_1()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(format!("({buffered} messages buffered)")),
                            )
                        }),
                ))
            })
            .child(self.list.render(
                "docker-logs",
                &logs,
                !self.show_timestamp,
                &search,
                height,
                empty.into_any_element(),
            ))
    }
}
