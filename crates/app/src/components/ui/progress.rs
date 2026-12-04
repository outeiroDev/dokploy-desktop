//! ≈ `components/ui/progress.tsx`: `h-4 w-full rounded-full bg-muted` co indicador `bg-primary`.

use gpui_kit::*;

use crate::globals::color;

/// `value` en 0..=100 (fóra de rango ou `NaN` = 0).
pub fn progress(value: f32) -> Div {
    let value = if value.is_finite() { value.clamp(0., 100.) } else { 0. };
    div()
        .relative()
        .flex()
        .items_center()
        .h_4()
        .w_full()
        .overflow_hidden()
        .rounded_full()
        .bg(color::muted())
        .child(div().h_full().w(relative(value / 100.)).bg(color::primary()))
}
