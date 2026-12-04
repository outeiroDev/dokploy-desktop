//! ≈ `components/shared/dialog-action.tsx`: diálogo de confirmación antes dunha acción.

use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::ButtonVariant;
use gpui_kit::*;

/// Abre a confirmación; `on_confirm` execútase ao premer "Confirm".
pub fn confirm(
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    destructive: bool,
    on_confirm: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let (title, description) = (title.into(), description.into());
    let on_confirm = Rc::new(on_confirm);
    window.open_alert_dialog(cx, move |alert, _, _| {
        let on_confirm = on_confirm.clone();
        alert
            .title(title.clone())
            .description(description.clone())
            .show_cancel(true)
            .cancel_text("Cancel")
            .ok_text("Confirm")
            .ok_variant(if destructive { ButtonVariant::Danger } else { ButtonVariant::Primary })
            .on_ok(move |_, window, cx| {
                on_confirm(window, cx);
                true
            })
    });
}
