//! Diálogo cun JSON de só lectura (o `<CodeEditor language="json" readOnly>` que usa
//! Dokploy para os `docker ... inspect`).

use std::future::Future;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};

enum State {
    Loading,
    Ready(SharedString),
    Failed(SharedString),
}

pub struct JsonView {
    state: State,
}

impl Render for JsonView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mono = cx.theme().mono_font_family.clone();
        match &self.state {
            State::Loading => div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .py_10()
                .text_sm()
                .text_color(color::muted_foreground())
                .child("Loading...")
                .child(icon(Lucide::LoaderCircle)),
            State::Failed(err) => div()
                .p_3()
                .rounded(radius::lg())
                .border_1()
                .border_color(color::alpha(color::destructive(), 0.3))
                .bg(color::alpha(color::destructive(), 0.1))
                .text_sm()
                .text_color(color::destructive())
                .child(err.clone()),
            State::Ready(json) => div().child(
                div()
                    .id("json")
                    .max_h(px(560.))
                    .overflow_y_scroll()
                    .p_4()
                    .rounded(radius::lg())
                    .border_1()
                    .border_color(color::border())
                    .bg(color::card())
                    .font_family(mono)
                    .text_xs()
                    .child(json.clone()),
            ),
        }
    }
}

/// Abre o diálogo e carga o JSON con `load`.
pub fn open<Fut>(
    window: &mut Window,
    cx: &mut App,
    title: &'static str,
    description: impl Into<SharedString>,
    load: Fut,
) where
    Fut: Future<Output = anyhow::Result<serde_json::Value>> + 'static,
{
    let view = cx.new(|_| JsonView { state: State::Loading });
    let weak = view.downgrade();
    cx.spawn(async move |cx| {
        let state = match load.await {
            Ok(value) => State::Ready(serde_json::to_string_pretty(&value).unwrap_or_default().into()),
            Err(err) => State::Failed(format!("{err:#}").into()),
        };
        weak.update(cx, |v, cx| {
            v.state = state;
            cx.notify();
        })
        .ok();
    })
    .detach();

    let description: SharedString = description.into();
    window.open_dialog(cx, move |dialog, window, _| {
        let width = window.viewport_size().width * 0.7;
        dialog
            .w(width)
            .title(title)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(div().text_sm().text_color(color::muted_foreground()).child(description.clone()))
                    .child(view.clone()),
            )
    });
}
