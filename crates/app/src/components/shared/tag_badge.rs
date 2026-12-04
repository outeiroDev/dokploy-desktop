//! ≈ `components/shared/tag-badge.tsx`: `Badge` coa cor da etiqueta
//! (`background: color+33`, `border: color+66`, `color: color`).

use gpui_kit::*;

use crate::globals::color;

/// `#rrggbb` → cor. `None` se non é un hex válido.
pub fn parse_hex(hex: &str) -> Option<Hsla> {
    let hex = hex.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    u32::from_str_radix(hex, 16).ok().map(|v| rgb(v).into())
}

/// `Badge` base: `rounded-4xl border px-2.5 py-0.5 text-xs font-medium`.
pub fn tag_badge(name: impl Into<SharedString>, tag_color: Option<&str>) -> Div {
    let base = div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .px_2p5()
        .py_0p5()
        .rounded_full()
        .border_1()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .child(name.into());
    match tag_color.and_then(parse_hex) {
        Some(c) => base
            .bg(c.opacity(0.2))
            .border_color(c.opacity(0.4))
            .text_color(c),
        // `variant="default"`
        None => base
            .bg(color::primary())
            .border_color(transparent_black())
            .text_color(color::primary_foreground()),
    }
}
