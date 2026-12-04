//! ≈ `components/dashboard/application/deployments/kill-build.tsx` (application e compose).

use gpui_kit::*;

use super::show_deployments::ShowDeployments;
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};

/// Botón "Kill Build" con confirmación.
pub fn button(entity: &Entity<ShowDeployments>, cx: &App) -> Button {
    let weak = entity.downgrade();
    Button::new("kill-button")
        .variant(Variant::Outline)
        .loading(entity.read(cx).is_busy("kill"))
        .on_click(move |_, window, cx| {
            let weak = weak.clone();
            dialog_action::confirm(
                window,
                cx,
                "Are you sure to kill the build?",
                "This will kill the build process",
                move |_, cx| {
                    weak.update(cx, |this, cx| this.header_action("kill", cx)).ok();
                },
            );
        })
        .child("Kill Build")
        .child(icon(Lucide::Scissors))
}
