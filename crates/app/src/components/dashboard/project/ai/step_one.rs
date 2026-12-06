//! ≈ `ai/step-one.tsx`: provedor de IA, descrición, servidor e exemplos.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::Textarea;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::template_generator::TemplateGenerator;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::form;
use crate::router::{self, Route, Settings};

const EXAMPLES: [&str; 5] = [
    "Make a personal blog",
    "Add a photo studio portfolio",
    "Create a personal ad blocker",
    "Build a social media dashboard",
    "Sendgrid service opensource analogue",
];

impl TemplateGenerator {
    pub(super) fn step_one(&self, cx: &mut Context<Self>) -> Div {
        let settings = self.ai_settings.clone().unwrap_or_default();
        let enabled = settings.iter().any(|a| a.is_enabled);
        if !enabled {
            return div().child(alert_block(
                AlertType::Warning,
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .child("AI features are not enabled")
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .child("To use AI-powered template generation, please ")
                            .child(
                                div()
                                    .id("enable-ai-link")
                                    .font_weight(FontWeight::MEDIUM)
                                    .underline()
                                    .cursor_pointer()
                                    .on_click(|_, window, cx| {
                                        window.close_all_dialogs(cx);
                                        router::navigate(Route::Settings(Settings::Ai), window, cx);
                                    })
                                    .child("enable AI in your settings"),
                            )
                            .child("."),
                    ),
            ));
        }
        let has_provider = !self.ai_id(cx).is_empty();
        let examples = EXAMPLES.iter().enumerate().map(|(i, example)| {
            Button::new(("ai-example", i))
                .variant(Variant::Outline)
                .size(Size::Sm)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.user_input.update(cx, |s, cx| s.set_value(*example, window, cx));
                    cx.notify();
                }))
                .child(*example)
        });
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(form::field(form::label("Select AI Provider"), self.provider.clone(), None, None))
            .when(has_provider, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Step 1: Describe Your Needs"))
                        .child(form::field(
                            form::label("Describe your template needs"),
                            Textarea::new(&self.user_input).min_h(px(100.)),
                            None,
                            None,
                        ))
                        .when(self.has_servers, |el| {
                            el.child(form::field(
                                form::label("Select the server where you want to deploy (optional)"),
                                self.server.clone(),
                                None,
                                None,
                            ))
                        })
                        .child(form::field(
                            form::label("Examples:"),
                            div().flex().flex_wrap().gap_2().children(examples),
                            None,
                            None,
                        )),
                )
            })
    }
}
