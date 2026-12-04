//! ≈ `components/ui/badge.tsx`.

use gpui_kit::*;

use crate::globals::{color, radius};

/// `variant="blue"`: `h-4 px-1 text-xs font-medium rounded-md dark:bg-blue-500/15 dark:text-blue-500`
pub fn blue(label: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .h_4()
        .px_1()
        .rounded(radius::md())
        .bg(color::alpha(color::blue_500(), 0.15))
        .text_color(color::blue_500())
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .child(label.into())
}

/// Resto de variantes de `badgeVariants`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    /// `bg-primary text-primary-foreground`
    Default,
    /// `bg-secondary text-secondary-foreground`
    Secondary,
    /// `bg-destructive/10 text-destructive dark:bg-destructive/20`
    Destructive,
    /// `border-border text-foreground`
    Outline,
    /// `dark:bg-yellow-500/15 dark:text-yellow-500` (h-4 px-1 rounded-md)
    Yellow,
    /// `dark:bg-emerald-500/15 dark:text-emerald-500` (h-4 px-1 rounded-md)
    Green,
    /// `dark:bg-red-500/15 text-destructive` (h-4 px-1 rounded-md)
    Red,
    /// `dark:bg-orange-500/15 dark:text-orange-500`
    Orange,
    /// `dark:bg-blue-500/15 dark:text-blue-500`
    Blue,
    /// `bg-white/15 text-foreground`
    Blank,
}

/// `yellow-500` de Tailwind v4.
fn yellow_500() -> Hsla {
    rgb(0xefb100).into()
}

/// `<Badge variant>`: `rounded-4xl border border-transparent px-2.5 py-0.5 text-xs font-medium`.
pub fn badge(variant: Variant, label: impl Into<SharedString>) -> Div {
    let base = div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .gap_1()
        .overflow_hidden()
        .border_1()
        .border_color(transparent_black())
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap();
    // Variantes "de cor": `h-4 px-1 py-1 rounded-md`.
    let pill = |el: Div, bg: Hsla, fg: Hsla| el.h_4().px_1().rounded(radius::md()).bg(bg).text_color(fg);
    let full = |el: Div| el.rounded_full().px_2p5().py_0p5();
    match variant {
        Variant::Default => full(base).bg(color::primary()).text_color(color::primary_foreground()),
        Variant::Secondary => full(base).bg(color::secondary()).text_color(color::foreground()),
        Variant::Destructive => full(base)
            .bg(color::alpha(color::destructive(), 0.2))
            .text_color(color::destructive()),
        Variant::Outline => full(base).border_color(color::border()).text_color(color::foreground()),
        Variant::Yellow => pill(base, color::alpha(yellow_500(), 0.15), yellow_500()),
        Variant::Green => pill(base, color::alpha(color::emerald_500(), 0.15), color::emerald_500()),
        Variant::Red => pill(base, color::alpha(color::red_500(), 0.15), color::destructive()),
        Variant::Orange => pill(base, color::alpha(rgb(0xff6900).into(), 0.15), rgb(0xff6900).into()),
        Variant::Blue => pill(base, color::alpha(color::blue_500(), 0.15), color::blue_500()),
        Variant::Blank => pill(base, hsla(0., 0., 1., 0.15), color::foreground()),
    }
    .child(label.into())
}
