//! ≈ a lista de "Watch Paths" de `general/generic/save-*-provider.tsx` e a de "Preview Labels"
//! de `preview-deployments/show-preview-settings.tsx`: badges cos valores + campo para engadir.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::form;
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::color;

pub enum ListEvent {
    Changed,
}

/// Badges cos valores + campo para engadir (Enter ou botón).
pub struct ListInput {
    id: SharedString,
    items: Vec<String>,
    input: Entity<InputState>,
    /// `true`: botón `size="icon"` con `Plus`; `false`: botón secundario "Add".
    icon_button: bool,
    _sub: Subscription,
}

impl EventEmitter<ListEvent> for ListInput {}

impl ListInput {
    pub fn new(
        id: &str,
        placeholder: &str,
        icon_button: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = form::input_state(placeholder.to_string(), window, cx);
        let sub = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.add(window, cx);
            }
        });
        Self {
            id: SharedString::from(id.to_string()),
            items: Vec::new(),
            input,
            icon_button,
            _sub: sub,
        }
    }

    pub fn items(&self) -> &[String] {
        &self.items
    }

    pub fn set_items(&mut self, items: Vec<String>, cx: &mut Context<Self>) {
        self.items = items;
        cx.notify();
    }

    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = form::value_trimmed(&self.input, cx);
        if value.is_empty() {
            return;
        }
        self.items.push(value);
        self.input.update(cx, |s, cx| s.set_value("", window, cx));
        cx.emit(ListEvent::Changed);
        cx.notify();
    }
}

impl Render for ListInput {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let id = self.id.clone();
        let badges = self.items.iter().enumerate().map(|(i, item)| {
            badge(BadgeVariant::Secondary, item.clone()).child(
                div()
                    .id((SharedString::from(format!("{id}-remove")), i))
                    .cursor_pointer()
                    .hover(|s| s.text_color(color::destructive()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if i < this.items.len() {
                            this.items.remove(i);
                            cx.emit(ListEvent::Changed);
                            cx.notify();
                        }
                    }))
                    .child(icon(Lucide::X).size_3()),
            )
        });
        let button = if self.icon_button {
            Button::new(SharedString::from(format!("{}-add", self.id)))
                .variant(Variant::Outline)
                .size(Size::Icon)
                .child(icon(Lucide::Plus))
        } else {
            Button::new(SharedString::from(format!("{}-add", self.id)))
                .variant(Variant::Secondary)
                .child("Add")
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .when(!self.items.is_empty(), |el| el.child(div().flex().flex_wrap().gap_2().children(badges)))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().flex_1().child(form::input(&self.input)))
                    .child(button.on_click(cx.listener(|this, _, window, cx| this.add(window, cx)))),
            )
    }
}
