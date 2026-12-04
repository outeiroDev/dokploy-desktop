//! ≈ `components/ui/switch.tsx` (tamaño por defecto: `h-5 w-9`, thumb `size-4`).

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::globals::color;

pub fn switch(
    id: impl Into<ElementId>,
    checked: bool,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .flex_shrink_0()
        .items_center()
        .h_5()
        .w_9()
        .p(px(1.))
        .rounded_full()
        // `data-checked:bg-primary`, `dark:data-unchecked:bg-input/80`
        .bg(if checked { color::primary() } else { color::alpha(color::input(), 0.8) })
        .when(checked, |el| el.justify_end())
        .when(disabled, |el| el.opacity(0.5))
        .when(!disabled, |el| el.cursor_pointer().on_click(on_click))
        .child(
            div()
                .size_4()
                .rounded_full()
                // `dark:data-checked:bg-primary-foreground`, `dark:data-unchecked:bg-foreground`
                .bg(if checked { color::primary_foreground() } else { color::foreground() }),
        )
}
