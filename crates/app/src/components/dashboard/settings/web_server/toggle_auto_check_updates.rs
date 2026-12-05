//! ≈ `settings/web-server/toggle-auto-check-updates.tsx`: interruptor "Automatically check
//! for new updates" gardado en `localStorage` (`enableAutoCheckUpdates`).

use gpui_kit::*;

use crate::components::ui::switch::switch;
use crate::globals::color;
use crate::utils::storage;

pub const STORAGE_KEY: &str = "enableAutoCheckUpdates";

pub struct ToggleAutoCheckUpdates {
    enabled: bool,
    /// `disabled` (mentres se buscan actualizacións).
    pub disabled: bool,
}

impl Default for ToggleAutoCheckUpdates {
    fn default() -> Self {
        Self {
            enabled: storage::get(STORAGE_KEY).as_deref() == Some("true"),
            disabled: false,
        }
    }
}

impl ToggleAutoCheckUpdates {
    fn toggle(&mut self, cx: &mut Context<Self>) {
        self.enabled = !self.enabled;
        storage::set(STORAGE_KEY, if self.enabled { "true" } else { "false" });
        cx.notify();
    }
}

impl Render for ToggleAutoCheckUpdates {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_4()
            .child(switch(
                "auto-check-updates",
                self.enabled,
                self.disabled,
                cx.listener(|this, _, _, cx| this.toggle(cx)),
            ))
            .child(
                div()
                    .id("auto-check-updates-label")
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(color::primary())
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        if !this.disabled {
                            this.toggle(cx);
                        }
                    }))
                    .child("Automatically check for new updates"),
            )
    }
}
