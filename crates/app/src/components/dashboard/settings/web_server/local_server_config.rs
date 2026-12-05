//! ≈ `settings/web-server/local-server-config.tsx`: acordeón "Connection settings" (porto
//! e usuario SSH do servidor local) que usa o terminal do servidor web. Gárdase en
//! `localStorage` (`localServerData`).

use std::rc::Rc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::shared::form;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::color;
use crate::utils::{Callback, storage};

const STORAGE_KEY: &str = "localServerData";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalServerData {
    pub port: u16,
    pub username: String,
}

/// `DEFAULT_LOCAL_SERVER_DATA`
impl Default for LocalServerData {
    fn default() -> Self {
        Self {
            port: 22,
            username: "root".into(),
        }
    }
}

/// `getLocalServerData()`: datos para o terminal do servidor local.
pub fn get_local_server_data() -> LocalServerData {
    let parsed = storage::get(STORAGE_KEY).and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());
    let Some(value) = parsed else { return LocalServerData::default() };
    match (
        value.get("port").and_then(serde_json::Value::as_u64).and_then(|p| u16::try_from(p).ok()),
        value.get("username").and_then(serde_json::Value::as_str),
    ) {
        (Some(port), Some(username)) => LocalServerData {
            port,
            username: username.to_string(),
        },
        _ => LocalServerData::default(),
    }
}

pub struct LocalServerConfig {
    open: bool,
    port: Entity<InputState>,
    username: Entity<InputState>,
    /// Valores gardados (para `formState.isDirty`).
    saved: LocalServerData,
    errors: (Option<&'static str>, Option<&'static str>),
    on_save: Callback,
    _subs: Vec<Subscription>,
}

impl LocalServerConfig {
    /// `<LocalServerConfig onSave>`
    pub fn new(on_save: impl Fn(&mut Window, &mut App) + 'static, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let saved = get_local_server_data();
        let port = cx.new(|cx| InputState::new(window, cx).default_value(saved.port.to_string()));
        let username = cx.new(|cx| InputState::new(window, cx).placeholder("root").default_value(saved.username.clone()));
        let subs = vec![
            cx.subscribe(&port, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.subscribe(&username, |_, _, _: &InputEvent, cx| cx.notify()),
        ];
        Self {
            open: false,
            port,
            username,
            saved,
            errors: (None, None),
            on_save: Rc::new(on_save),
            _subs: subs,
        }
    }

    /// O `onChange` do porto: baleiro = 1; se non é número mantense o anterior.
    fn port_value(&self, cx: &App) -> u16 {
        let raw = form::value(&self.port, cx);
        if raw.trim().is_empty() {
            return 1;
        }
        raw.trim().parse().unwrap_or(self.saved.port)
    }

    fn current(&self, cx: &App) -> LocalServerData {
        LocalServerData {
            port: self.port_value(cx),
            username: form::value(&self.username, cx),
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let data = self.current(cx);
        self.errors = (
            (data.port < 1).then_some("Port must be higher than 0"),
            data.username.is_empty().then_some("Username is required"),
        );
        cx.notify();
        if self.errors != (None, None) {
            return;
        }
        let json = serde_json::json!({ "port": data.port, "username": data.username });
        storage::set(STORAGE_KEY, &json.to_string());
        self.saved = data;
        (self.on_save)(window, cx);
    }
}

impl Render for LocalServerConfig {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dirty = self.current(cx) != self.saved;
        div()
            .flex()
            .flex_col()
            .border_b_1()
            .border_color(color::border())
            .child(
                div()
                    .id("local-server-config-trigger")
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_1()
                    .py_2()
                    .mb_2()
                    .rounded_lg()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .hover(|s| s.bg(color::alpha(color::muted(), 0.5)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open = !this.open;
                        cx.notify();
                    }))
                    .child(div().flex().items_center().gap_2().child(icon(Lucide::Settings)).child("Connection settings"))
                    .child(icon(if self.open { Lucide::ChevronUp } else { Lucide::ChevronDown }).text_color(color::muted_foreground())),
            )
            .when(self.open, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .px_1()
                        .pb_4()
                        .child(
                            div()
                                .flex()
                                .gap_4()
                                .child(
                                    div()
                                        .flex_1()
                                        .child(form::item(form::label("Port"), form::input(&self.port), None, self.errors.0.map(Into::into))),
                                )
                                .child(div().flex_1().child(form::item(
                                    form::label("Username"),
                                    form::input(&self.username),
                                    None,
                                    self.errors.1.map(Into::into),
                                ))),
                        )
                        .child(
                            div().flex().justify_end().child(
                                Button::new("local-server-config-save")
                                    .variant(Variant::Default)
                                    .disabled(!dirty)
                                    .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                                    .child("Save"),
                            ),
                        ),
                )
            })
    }
}
