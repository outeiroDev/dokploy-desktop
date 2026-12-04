//! ≈ `components/ui/tabs.tsx` (variante `default`): `TabsList` + `TabsTrigger`.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::globals::{color, radius};

/// `<TabsList>`: `inline-flex h-10 rounded-lg p-1 bg-muted text-muted-foreground`.
/// `tabs`: (valor, título). `on_select` recibe o valor.
pub fn tabs_list(
    id: &'static str,
    tabs: &[(&'static str, &'static str)],
    active: &str,
    on_select: impl Fn(&str, &mut Window, &mut App) + 'static,
) -> Div {
    let on_select = Rc::new(on_select);
    div()
        .flex()
        .items_center()
        .h_10()
        .p_1()
        .rounded(radius::lg())
        .bg(color::muted())
        .text_color(color::muted_foreground())
        .children(tabs.iter().map(|&(value, title)| {
            let is_active = value == active;
            let on_select = on_select.clone();
            div()
                .id(SharedString::from(format!("{id}-{value}")))
                .flex()
                .items_center()
                .justify_center()
                .h_full()
                .px_3()
                .py_1p5()
                .rounded(radius::md())
                .border_1()
                .border_color(transparent_black())
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .whitespace_nowrap()
                .cursor_pointer()
                .hover(|s| s.text_color(color::foreground()))
                // `dark:data-active:border-input dark:data-active:bg-input/30 shadow-sm`
                .when(is_active, |el| {
                    el.bg(color::alpha(color::input(), 0.3))
                        .border_color(color::input())
                        .text_color(color::foreground())
                        .shadow_sm()
                })
                .on_click(move |_, window, cx| on_select(value, window, cx))
                .child(title)
        }))
}
