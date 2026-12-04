//! Mesma firma que usaba este porte; delega no `sonner` común.

use gpui_kit::*;

pub fn success(message: impl Into<SharedString>, _: &mut Window, cx: &mut App) {
    crate::components::ui::sonner::success(message, None, cx);
}

pub fn error(message: impl Into<SharedString>, _: &mut Window, cx: &mut App) {
    crate::components::ui::sonner::error(message, cx);
}
