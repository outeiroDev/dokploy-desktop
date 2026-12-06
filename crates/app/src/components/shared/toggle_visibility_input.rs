//! ≈ `components/shared/toggle-visibility-input.tsx`

use gpui_kit::*;

use crate::components::ui::form::{copy_button, disabled_input};
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::color;

/// `<ToggleVisibilityInput disabled value>`: contrasinal oculto co ollo para amosalo
/// (`visible` vive na vista pai) e o botón de copiar.
pub fn toggle_visibility_input(
    id: impl Into<SharedString>,
    value: impl Into<SharedString>,
    visible: bool,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let id: SharedString = id.into();
    let value: SharedString = value.into();
    div()
        .flex()
        .w_full()
        .items_center()
        .gap_2()
        .child(
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .child(disabled_input(value.clone(), !visible).pr_10())
                .child(
                    div()
                        .id(SharedString::from(format!("{id}-eye")))
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .right_0()
                        .pr_3()
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .text_color(color::muted_foreground())
                        .hover(|s| s.text_color(color::foreground()))
                        .on_click(on_toggle)
                        .child(icon(if visible { Lucide::EyeOff } else { Lucide::Eye })),
                ),
        )
        .child(copy_button(SharedString::from(format!("{id}-copy")), value))
}
