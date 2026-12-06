//! ≈ `servers/actions/builds-concurrency.tsx`: cantos builds corren á vez nun servidor
//! remoto (`server_id`) ou no servidor de Dokploy (sen `server_id`). Non se pinta en cloud.

use dokploy_api::routers::{server, settings};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;

use crate::components::dashboard::settings::web_server_settings::{self, WebServerSettingsQuery};
use crate::components::ui::button::{Button, Size};
use crate::components::ui::{input, sonner};
use crate::globals::{color, radius};
use crate::utils::{api, session};

const MAX_CONCURRENCY: u32 = 100;

pub struct BuildsConcurrency {
    server_id: Option<String>,
    label: Option<SharedString>,
    /// `getWebServerSettings` (sen `serverId`).
    web_server: Entity<WebServerSettingsQuery>,
    /// `server.one` (con `serverId`): `(name, ipAddress, buildsConcurrency)`.
    server: Option<(String, String, u32)>,
    value: Entity<InputState>,
    /// Último `current` co que se reseteou o input (`useEffect(..., [current])`).
    synced: Option<u32>,
    pending: bool,
    _subs: Vec<Subscription>,
}

impl BuildsConcurrency {
    pub fn new(server_id: Option<String>, label: Option<SharedString>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let web_server = web_server_settings::get(cx);
        let value = cx.new(|cx| InputState::new(window, cx).default_value("1"));
        let subs = vec![
            cx.observe_in(&web_server, window, |this, _, window, cx| this.sync(window, cx)),
            cx.subscribe(&value, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        let mut this = Self {
            server_id,
            label,
            web_server,
            server: None,
            value,
            synced: None,
            pending: false,
            _subs: subs,
        };
        this.refetch_server(window, cx);
        this.sync(window, cx);
        this
    }

    fn refetch_server(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.server_id.clone() else { return };
        let request = api::call(cx, move |c| async move { server::one(&c, &id).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                if let Ok(s) = result {
                    this.server = Some((s.name, s.ip_address, s.builds_concurrency));
                    this.sync(window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn current(&self, cx: &App) -> Option<u32> {
        match self.server_id {
            Some(_) => self.server.as_ref().map(|s| s.2),
            None => self.web_server.read(cx).data.as_ref().and_then(|d| d.builds_concurrency),
        }
    }

    /// `useEffect(() => { if (current) setValue(String(current)) }, [current])`
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.current(cx).filter(|c| *c > 0);
        if current.is_some() && current != self.synced {
            self.synced = current;
            let text = current.unwrap_or(1).to_string();
            self.value.update(cx, |s, cx| s.set_value(text, window, cx));
        }
        cx.notify();
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // `clamp(Number.parseInt(value, 10) || 1)`
        let raw = self.value.read(cx).value().to_string();
        let parsed = parse_int(&raw).filter(|n| *n != 0).unwrap_or(1).clamp(1, MAX_CONCURRENCY as i64) as u32;
        self.value.update(cx, |s, cx| s.set_value(parsed.to_string(), window, cx));
        self.pending = true;
        cx.notify();
        let server_id = self.server_id.clone();
        let request = api::call(cx, move |c| async move {
            match server_id {
                Some(id) => server::update_builds_concurrency(&c, &id, parsed).await,
                None => settings::update_builds_concurrency(&c, parsed).await,
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        if this.server_id.is_some() {
                            this.refetch_server(window, cx);
                        } else {
                            web_server_settings::refetch(cx);
                        }
                        sonner::success("Builds concurrency updated", None, cx);
                    }
                    Err(_) => {
                        sonner::error("Error updating builds concurrency", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// `Number.parseInt(value, 10)`: díxitos iniciais (con signo), `None` se non hai.
fn parse_int(raw: &str) -> Option<i64> {
    let s = raw.trim_start();
    let (sign, rest) = match s.strip_prefix('-') {
        Some(r) => (-1, r),
        None => (1, s.strip_prefix('+').unwrap_or(s)),
    };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<i64>().ok().map(|n| sign * n)
}

impl Render for BuildsConcurrency {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // `if (isCloud) return null;`
        if session::session(cx).read(cx).is_cloud {
            return div();
        }
        let current = self.current(cx).unwrap_or(1);
        // `Number(value) !== (current ?? 1)`
        let has_changes = self.value.read(cx).value().trim().parse::<f64>().ok() != Some(current as f64);
        let name: SharedString = self
            .label
            .clone()
            .or_else(|| self.server.as_ref().map(|s| s.0.clone().into()))
            .unwrap_or_else(|| "Dokploy Server".into());
        let badge: SharedString = match self.server_id {
            Some(_) => self.server.as_ref().map(|s| s.1.clone()).unwrap_or_else(|| "remote server".into()).into(),
            None => "local host".into(),
        };
        let id: SharedString = format!("builds-concurrency-{}", self.server_id.as_deref().unwrap_or("local")).into();
        // `flex flex-col gap-3 rounded-lg border p-3`
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(name))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(color::muted_foreground())
                                    .rounded(radius::sm())
                                    .border_1()
                                    .border_color(color::border())
                                    .px_1p5()
                                    .py_0p5()
                                    .child(badge),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(input::input(&self.value, px(80.)).w(px(80.)))
                            .child(
                                Button::new(id)
                                    .size(Size::Sm)
                                    .loading(self.pending)
                                    .disabled(!has_changes)
                                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
                                    .child("Save"),
                            ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::parse_int;

    #[test]
    fn parse_int_like_js() {
        assert_eq!(parse_int("4"), Some(4));
        assert_eq!(parse_int(" 12abc"), Some(12));
        assert_eq!(parse_int("-3"), Some(-3));
        assert_eq!(parse_int("abc"), None);
        assert_eq!(parse_int(""), None);
    }
}
