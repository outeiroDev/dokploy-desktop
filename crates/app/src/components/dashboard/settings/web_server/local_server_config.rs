//! ≈ `components/dashboard/settings/web-server/local-server-config.tsx`: "Connection
//! settings" (porto e usuario SSH) do terminal do servidor de Dokploy, gardados en
//! `localStorage["localServerData"]`.

use std::rc::Rc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::json;

use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::input;
use crate::globals::{color, radius};
use crate::utils::storage;

const STORAGE_KEY: &str = "localServerData";

/// `{ port, username }`; por defecto `22` e `root`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalServerData {
    pub port: u16,
    pub username: String,
}

impl Default for LocalServerData {
    fn default() -> Self {
        Self {
            port: 22,
            username: "root".into(),
        }
    }
}

impl LocalServerData {
    /// `JSON.parse(localStorage.getItem(...))`, ou o valor por defecto se non hai ou non vale.
    pub fn parse(json: Option<&str>) -> Self {
        let Some(value) = json.and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok()) else {
            return Self::default();
        };
        let default = Self::default();
        Self {
            port: value["port"]
                .as_u64()
                .and_then(|p| u16::try_from(p).ok())
                .unwrap_or(default.port),
            username: value["username"].as_str().map_or(default.username, str::to_string),
        }
    }

    fn to_json(&self) -> String {
        json!({ "port": self.port, "username": self.username }).to_string()
    }
}

/// `getLocalServerData()`
pub fn get_local_server_data() -> LocalServerData {
    LocalServerData::parse(storage::get(STORAGE_KEY).as_deref())
}

/// Valida o formulario: `port` ≥ 1 ("Port must be higher than 0") e `username` non baleiro.
pub fn validate(port: &str, username: &str) -> Result<LocalServerData, (Option<&'static str>, Option<&'static str>)> {
    // `onChange`: baleiro → 1; se non, `parseInt`.
    let port = if port.trim().is_empty() { Some(1) } else { port.trim().parse::<u32>().ok() };
    let port_error = match port {
        Some(p) if (1..=u16::MAX as u32).contains(&p) => None,
        _ => Some("Port must be higher than 0"),
    };
    let username_error = username.trim().is_empty().then_some("Username is required");
    match (port_error, username_error) {
        (None, None) => Ok(LocalServerData {
            port: port.unwrap_or(1) as u16,
            username: username.to_string(),
        }),
        errors => Err(errors),
    }
}

pub struct LocalServerConfig {
    open: bool,
    saved: LocalServerData,
    port: Entity<InputState>,
    username: Entity<InputState>,
    errors: (Option<&'static str>, Option<&'static str>),
    on_save: Rc<dyn Fn(&mut App)>,
    _subs: Vec<Subscription>,
}

impl LocalServerConfig {
    pub fn new(on_save: impl Fn(&mut App) + 'static, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let saved = get_local_server_data();
        let port = cx.new(|cx| InputState::new(window, cx).default_value(saved.port.to_string()));
        let username = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("root")
                .default_value(saved.username.clone())
        });
        let subs = [&port, &username]
            .map(|state| {
                cx.subscribe(state, |_, _, e: &InputEvent, cx| {
                    if matches!(e, InputEvent::Change) {
                        cx.notify();
                    }
                })
            })
            .into();
        Self {
            open: false,
            saved,
            port,
            username,
            errors: (None, None),
            on_save: Rc::new(on_save),
            _subs: subs,
        }
    }

    fn values(&self, cx: &App) -> (String, String) {
        (
            self.port.read(cx).value().to_string(),
            self.username.read(cx).value().to_string(),
        )
    }

    /// `form.formState.isDirty`
    fn dirty(&self, cx: &App) -> bool {
        let (port, username) = self.values(cx);
        port != self.saved.port.to_string() || username != self.saved.username
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let (port, username) = self.values(cx);
        match validate(&port, &username) {
            Ok(data) => {
                storage::set(STORAGE_KEY, &data.to_json());
                self.saved = data;
                self.errors = (None, None);
                (self.on_save)(cx);
            }
            Err(errors) => self.errors = errors,
        }
        cx.notify();
    }
}

fn field(label: &'static str, input: AnyElement, error: Option<&'static str>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .flex_1()
        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(label))
        .child(input)
        .when_some(error, |el, e| {
            el.child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(color::destructive())
                    .child(e),
            )
        })
}

impl Render for LocalServerConfig {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.open;
        let dirty = self.dirty(cx);
        // `AccordionTrigger` con `buttonVariants({ variant: "ghost" })`.
        let trigger = div()
            .id("local-server-config-trigger")
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .h_10()
            .px_1()
            .mb_2()
            .rounded(radius::md())
            .cursor_pointer()
            .hover(|s| s.bg(color::muted()))
            .on_click(cx.listener(|this, _, _, cx| {
                this.open = !this.open;
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child(icon(Lucide::Settings))
                    .child("Connection settings"),
            )
            .child(
                icon(if open { Lucide::ChevronUp } else { Lucide::ChevronDown }).text_color(color::muted_foreground()),
            );

        div().flex().flex_col().child(trigger).when(open, |el| {
            el.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px_1()
                    .child(
                        div()
                            .flex()
                            .gap_4()
                            .child(field(
                                "Port",
                                input::input(&self.port, px(10_000.)).into_any_element(),
                                self.errors.0,
                            ))
                            .child(field(
                                "Username",
                                input::input(&self.username, px(10_000.)).into_any_element(),
                                self.errors.1,
                            )),
                    )
                    .child(
                        div().flex().justify_end().child(
                            Button::new("local-server-config-save")
                                .variant(Variant::Default)
                                .disabled(!dirty)
                                .on_click(cx.listener(|this, _, _, cx| this.save(cx)))
                                .child("Save"),
                        ),
                    ),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{LocalServerData, validate};

    #[test]
    fn parses_local_storage_value() {
        assert_eq!(LocalServerData::parse(None), LocalServerData::default());
        assert_eq!(LocalServerData::parse(Some("not json")), LocalServerData::default());
        assert_eq!(
            LocalServerData::parse(Some(r#"{"port":2222,"username":"deploy"}"#)),
            LocalServerData {
                port: 2222,
                username: "deploy".into()
            }
        );
        let data = LocalServerData {
            port: 2200,
            username: "ubuntu".into(),
        };
        assert_eq!(LocalServerData::parse(Some(&data.to_json())), data);
    }

    #[test]
    fn validates_like_the_zod_schema() {
        assert_eq!(
            validate("22", "root"),
            Ok(LocalServerData {
                port: 22,
                username: "root".into()
            })
        );
        assert_eq!(validate("", "root").map(|d| d.port), Ok(1));
        assert_eq!(validate("0", "root"), Err((Some("Port must be higher than 0"), None)));
        assert_eq!(validate("abc", ""), Err((Some("Port must be higher than 0"), Some("Username is required"))));
    }
}
