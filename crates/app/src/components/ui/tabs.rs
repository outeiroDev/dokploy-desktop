//! ≈ `components/ui/tabs.tsx` (variante por defecto).

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::globals::{color, radius};

/// `TabsList`: `inline-flex w-fit items-center rounded-lg p-1 h-10 bg-muted text-muted-foreground`.
pub fn list() -> Div {
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .h_10()
        .p_1()
        .rounded(radius::lg())
        .bg(color::muted())
        .text_color(color::muted_foreground())
}

/// `TabsTrigger`: `rounded-md border border-transparent px-3 py-1.5 text-sm font-medium`;
/// activo: `dark:border-input dark:bg-input/30 dark:text-foreground shadow-sm`.
pub fn trigger(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .flex_1()
        .h_full()
        .items_center()
        .justify_center()
        .gap_1p5()
        .px_3()
        .py_1p5()
        .rounded(radius::md())
        .border_1()
        .border_color(transparent_black())
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer()
        .when(active, |el| {
            el.border_color(color::input())
                .bg(color::alpha(color::input(), 0.3))
                .text_color(color::foreground())
                .shadow_sm()
        })
        .when(!active, |el| {
            el.text_color(color::muted_foreground())
                .hover(|s| s.text_color(color::foreground()))
        })
        .on_click(on_click)
        .child(label.into())
}
