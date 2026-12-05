//! ≈ `components/dashboard/sandbox/sandbox-console.tsx`: consola sobre o WebSocket
//! `/sandbox-exec` (cada comando corre con `sh -c` dentro do workdir).

use dokploy_api::WsMessage;
use dokploy_api::routers::sandbox;
use futures::channel::mpsc;
use futures::{SinkExt as _, StreamExt as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::Value;

use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::card;
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};
use crate::utils::api;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Cmd,
    Stdout,
    Stderr,
    Exit,
    Error,
}

/// Eventos do lector de tokio cara á UI.
enum Event {
    Connected,
    Closed(Option<String>),
    Message(String),
}

pub struct SandboxConsole {
    sandbox_id: String,
    enabled: bool,
    workdir: String,
    lines: Vec<(Kind, String)>,
    command: Entity<InputState>,
    running: bool,
    connected: bool,
    outgoing: Option<mpsc::UnboundedSender<String>>,
    scroll: ScrollHandle,
    _socket: Option<Task<()>>,
    _subscription: Subscription,
}

impl SandboxConsole {
    pub fn new(sandbox_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let command = cx.new(|cx| InputState::new(window, cx).placeholder("echo hello"));
        let subscription = cx.subscribe_in(&command, window, |this, _, event: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.run(window, cx);
            }
        });
        Self {
            sandbox_id,
            enabled: false,
            workdir: "/".into(),
            lines: Vec::new(),
            command,
            running: false,
            connected: false,
            outgoing: None,
            scroll: ScrollHandle::new(),
            _socket: None,
            _subscription: subscription,
        }
    }

    /// O pai chama isto en cada refresco: conecta ao pasar a `running` e desconecta se para.
    pub fn set_state(&mut self, enabled: bool, workdir: String, cx: &mut Context<Self>) {
        self.workdir = workdir;
        if enabled == self.enabled {
            return;
        }
        self.enabled = enabled;
        if enabled {
            self.connect(cx);
        } else {
            self._socket = None;
            self.outgoing = None;
            self.connected = false;
            self.running = false;
        }
        cx.notify();
    }

    fn connect(&mut self, cx: &mut Context<Self>) {
        let (out_tx, mut out_rx) = mpsc::unbounded::<String>();
        let (mut in_tx, mut in_rx) = mpsc::unbounded::<Event>();
        let id = self.sandbox_id.clone();
        let socket = api::call(cx, move |c| async move {
            let mut ws = match sandbox::exec_socket(&c, &id).await {
                Ok(ws) => ws,
                Err(err) => {
                    let _ = in_tx.send(Event::Closed(Some(err.to_string()))).await;
                    return Ok(());
                }
            };
            let _ = in_tx.send(Event::Connected).await;
            loop {
                tokio::select! {
                    msg = ws.next() => match msg {
                        Some(Ok(WsMessage::Text(text))) => {
                            if in_tx.send(Event::Message(text.to_string())).await.is_err() { break; }
                        }
                        Some(Ok(WsMessage::Close(frame))) => {
                            let reason = frame
                                .filter(|f| u16::from(f.code) >= 4000)
                                .map(|f| if f.reason.is_empty() { "Connection closed".to_string() } else { f.reason.to_string() });
                            let _ = in_tx.send(Event::Closed(reason)).await;
                            break;
                        }
                        Some(Ok(_)) => {}
                        Some(Err(_)) | None => {
                            let _ = in_tx.send(Event::Closed(None)).await;
                            break;
                        }
                    },
                    cmd = out_rx.next() => match cmd {
                        Some(cmd) => {
                            let payload = serde_json::json!({ "type": "exec", "cmd": cmd }).to_string();
                            if ws.send(WsMessage::text(payload)).await.is_err() { break; }
                        }
                        // A UI pechouse: pechamos o socket.
                        None => break,
                    },
                }
            }
            let _ = ws.close(None).await;
            Ok(())
        });
        drop(socket);
        self.outgoing = Some(out_tx);
        self._socket = Some(cx.spawn(async move |this, cx| {
            while let Some(event) = in_rx.next().await {
                if this.update(cx, |this, cx| this.on_event(event, cx)).is_err() {
                    break;
                }
            }
        }));
    }

    fn on_event(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Connected => self.connected = true,
            Event::Closed(reason) => {
                self.connected = false;
                self.running = false;
                if let Some(reason) = reason {
                    self.append(Kind::Error, reason);
                }
            }
            Event::Message(raw) => {
                let Ok(msg) = serde_json::from_str::<Value>(&raw) else { return };
                let text = |key: &str| msg.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
                match msg.get("type").and_then(Value::as_str) {
                    Some("stdout") => self.append(Kind::Stdout, text("data")),
                    Some("stderr") => self.append(Kind::Stderr, text("data")),
                    Some("exit") => {
                        let code = msg.get("exitCode").and_then(Value::as_i64).unwrap_or_default();
                        let timed_out = msg.get("timedOut").and_then(Value::as_bool).unwrap_or(false);
                        self.append(
                            Kind::Exit,
                            if timed_out {
                                format!("[timed out, exit code {code}]")
                            } else {
                                format!("[exit code {code}]")
                            },
                        );
                        self.running = false;
                    }
                    Some("error") => {
                        self.append(Kind::Error, text("message"));
                        self.running = false;
                    }
                    _ => {}
                }
            }
        }
        cx.notify();
    }

    /// Xunta stdout/stderr consecutivos ata o salto de liña, igual que `append` en Dokploy.
    fn append(&mut self, kind: Kind, text: String) {
        if let Some((last_kind, last)) = self.lines.last_mut()
            && matches!(kind, Kind::Stdout | Kind::Stderr)
            && *last_kind == kind
            && !last.ends_with('\n')
        {
            last.push_str(&text);
        } else {
            self.lines.push((kind, text));
        }
        self.scroll.scroll_to_bottom();
    }

    fn run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cmd = self.command.read(cx).value().trim().to_string();
        let Some(out) = &self.outgoing else { return };
        if cmd.is_empty() || !self.connected || self.running {
            return;
        }
        if out.unbounded_send(cmd.clone()).is_err() {
            return;
        }
        self.append(Kind::Cmd, format!("$ {cmd}"));
        self.running = true;
        self.command.update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }
}

impl Render for SandboxConsole {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let status = if !self.enabled {
            "sandbox is not running"
        } else if self.connected {
            "connected"
        } else {
            "connecting..."
        };
        let can_type = self.enabled && self.connected;

        card::card()
            .bg(color::background())
            .child(
                card::card_header()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xl()
                            .font_weight(FontWeight::MEDIUM)
                            .child(icon(Lucide::Terminal).size_5().text_color(color::muted_foreground()))
                            .child("Console")
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::NORMAL)
                                    .text_color(color::muted_foreground())
                                    .child(status),
                            ),
                    )
                    .child(
                        Button::new("console-clear")
                            .variant(Variant::Ghost)
                            .size(Size::Sm)
                            .disabled(self.lines.is_empty())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.lines.clear();
                                cx.notify();
                            }))
                            .child(icon(Lucide::Eraser))
                            .child("Clear"),
                    ),
            )
            .child(
                card::card_content()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .id("console-output")
                            .h(px(360.))
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .rounded(radius::lg())
                            .border_1()
                            .border_color(color::border())
                            .bg(color::alpha(color::muted(), 0.3))
                            .p_3()
                            .font_family("monospace")
                            .text_xs()
                            .when(self.lines.is_empty(), |el| {
                                el.child(div().text_color(color::muted_foreground()).child(format!(
                                    "Commands run with `sh -c` inside {}. Output streams here.",
                                    self.workdir
                                )))
                            })
                            .children(self.lines.iter().map(|(kind, text)| {
                                let line = div().whitespace_normal().child(text.clone());
                                match kind {
                                    Kind::Cmd => line.text_color(color::primary()).font_weight(FontWeight::SEMIBOLD),
                                    Kind::Stdout => line.text_color(color::foreground()),
                                    Kind::Stderr => line.text_color(color::orange_500()),
                                    Kind::Exit => line.text_color(color::muted_foreground()).italic(),
                                    Kind::Error => line.text_color(color::destructive()),
                                }
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(div().flex_1().font_family("monospace").child(Input::new(&self.command).disabled(!can_type)))
                            .child(
                                Button::new("console-run")
                                    .disabled(!can_type || self.running)
                                    .on_click(cx.listener(|this, _, window, cx| this.run(window, cx)))
                                    .child(icon(if self.running { Lucide::LoaderCircle } else { Lucide::Play }))
                                    .child("Run"),
                            ),
                    ),
            )
    }
}
