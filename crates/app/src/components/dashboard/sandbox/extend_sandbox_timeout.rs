//! ≈ `components/dashboard/sandbox/extend-sandbox-timeout.tsx`.


use dokploy_api::routers::sandbox;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::color;
use crate::utils::api;

type OnSaved = crate::utils::Callback;

pub struct ExtendSandboxTimeout {
    sandbox_id: String,
    minutes: Entity<InputState>,
    error: Option<&'static str>,
    pending: bool,
    on_saved: OnSaved,
}

/// Botón "Extend timeout".
pub fn button(sandbox_id: String, current_timeout_ms: i64, on_saved: OnSaved) -> Button {
    Button::new("extend-timeout")
        .variant(Variant::Outline)
        .on_click(move |_, window, cx| {
            let view = cx.new(|cx| {
                let minutes = ((current_timeout_ms as f64 / 60_000.).round() as i64).max(1);
                ExtendSandboxTimeout {
                    sandbox_id: sandbox_id.clone(),
                    minutes: cx.new(|cx| InputState::new(window, cx).default_value(minutes.to_string())),
                    error: None,
                    pending: false,
                    on_saved: on_saved.clone(),
                }
            });
            window.open_dialog(cx, move |dialog, _, _| {
                dialog
                    .w(px(448.))
                    .title(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Extend timeout"))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::NORMAL)
                                    .text_color(color::muted_foreground())
                                    .child("The sandbox will be killed this many minutes after its last activity."),
                            ),
                    )
                    .child(view.clone())
            });
        })
        .child(icon(Lucide::Clock))
        .child("Extend timeout")
}

impl ExtendSandboxTimeout {
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let minutes = self.minutes.read(cx).value().trim().parse::<f64>().ok();
        let Some(minutes) = minutes.filter(|m| (1.0..=1440.).contains(m)) else {
            self.error = Some("Number must be between 1 and 1440");
            cx.notify();
            return;
        };
        self.error = None;
        self.pending = true;
        cx.notify();
        let id = self.sandbox_id.clone();
        let timeout_ms = (minutes * 60_000.).round() as i64;
        let request = api::call(cx, move |c| async move { sandbox::set_timeout(&c, &id, timeout_ms).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Timeout updated", None, cx);
                        (this.on_saved)(window, cx);
                        window.close_dialog(cx);
                    }
                    Err(_) => {
                        sonner::error("Error updating the timeout", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ExtendSandboxTimeout {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).child("Timeout (minutes)"))
                    .child(Input::new(&self.minutes))
                    .when_some(self.error, |el, e| {
                        el.child(div().text_sm().text_color(color::destructive()).child(e))
                    }),
            )
            .child(
                div().flex().justify_end().child(
                    Button::new("save-timeout")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child("Save"),
                ),
            )
    }
}
