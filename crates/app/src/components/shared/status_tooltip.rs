//! ≈ `components/shared/status-tooltip.tsx`: punto de cor co estado e tooltip.

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;

use crate::globals::color;

/// `green-500` / `yellow-500` de Tailwind v4.
fn green_500() -> Hsla {
    rgb(0x00c950).into()
}
fn yellow_500() -> Hsla {
    rgb(0xefb100).into()
}

/// `<StatusTooltip status className="size-*">`. Estados descoñecidos non pintan nada.
pub fn status_tooltip(id: impl Into<ElementId>, status: Option<&str>, size: Pixels) -> AnyElement {
    let (bg, label) = match status {
        // `bg-muted-foreground dark:bg-card`
        Some("idle") => (color::card(), "Idle"),
        Some("error") => (color::destructive(), "Error"),
        Some("done") => (green_500(), "Done"),
        Some("cancelled") => (color::muted_foreground(), "Cancelled"),
        Some("running") => (yellow_500(), "Running"),
        _ => return div().into_any_element(),
    };
    div()
        .id(id.into())
        .size(size)
        .flex_shrink_0()
        .rounded_full()
        .bg(bg)
        .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
        .into_any_element()
}
