//! ≈ `components/dashboard/application/deployments/clear-deployments.tsx` (application e compose).

use gpui_kit::*;

use super::show_deployments::ShowDeployments;
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};

/// Botón "Clear deployments" con confirmación.
pub fn button(entity: &Entity<ShowDeployments>, cx: &App) -> Button {
    let weak = entity.downgrade();
    Button::new("clear-button")
        .variant(Variant::Outline)
        .loading(entity.read(cx).is_busy("clear"))
        .on_click(move |_, window, cx| {
            let weak = weak.clone();
            dialog_action::confirm(
                window,
                cx,
                "Are you sure you want to clear old deployments?",
                "This will delete all old deployment records and logs, keeping only the active deployment (the most recent successful one).",
                move |_, cx| {
                    weak.update(cx, |this, cx| this.header_action("clear", cx)).ok();
                },
            );
        })
        .child("Clear deployments")
        .child(icon(Lucide::Paintbrush))
}
