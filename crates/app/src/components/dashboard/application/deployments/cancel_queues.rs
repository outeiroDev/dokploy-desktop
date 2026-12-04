//! ≈ `components/dashboard/application/deployments/cancel-queues.tsx` (application e compose).

use gpui_kit::*;

use super::show_deployments::ShowDeployments;
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};

/// Botón "Cancel Queues" con confirmación.
pub fn button(entity: &Entity<ShowDeployments>, cx: &App) -> Button {
    let weak = entity.downgrade();
    Button::new("cancel-button")
        .variant(Variant::Destructive)
        .loading(entity.read(cx).is_busy("cancel"))
        .on_click(move |_, window, cx| {
            let weak = weak.clone();
            dialog_action::confirm(
                window,
                cx,
                "Are you sure to cancel the incoming deployments?",
                "This will cancel all the incoming deployments",
                move |_, cx| {
                    weak.update(cx, |this, cx| this.header_action("cancel", cx)).ok();
                },
            );
        })
        .child("Cancel Queues")
        .child(icon(Lucide::Ban))
}
