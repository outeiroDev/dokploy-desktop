//! ≈ `components/ui/select.tsx`: o trigger (`h-10 rounded-lg border-input bg-input/30`)
//! cun menú despregable de `gpui-kit` para as opcións.

use std::rc::Rc;

use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::*;

use crate::globals::{color, radius};

pub struct SelectOption {
    pub value: SharedString,
    pub label: SharedString,
}

impl SelectOption {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}

/// `<Select value onValueChange>` + `<SelectTrigger className="w-[...]">`.
pub fn select(
    id: impl Into<ElementId>,
    width: Pixels,
    options: Vec<SelectOption>,
    selected: &str,
    on_change: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label = options
        .iter()
        .find(|o| o.value.as_ref() == selected)
        .map(|o| o.label.clone())
        .unwrap_or_default();
    let selected: SharedString = selected.to_string().into();
    let on_change = Rc::new(on_change);
    let options = Rc::new(options);
    Button::new(id)
        .outline()
        .dropdown_caret(true)
        .label(label)
        .w(width)
        .h_10()
        .rounded(radius::lg())
        .border_color(color::input())
        .bg(color::alpha(color::input(), 0.3))
        .dropdown_menu(move |mut menu, _, _| {
            for option in options.iter() {
                let value = option.value.clone();
                let on_change = on_change.clone();
                menu = menu.item(
                    PopupMenuItem::new(option.label.clone())
                        .checked(option.value == selected)
                        .on_click(move |_, window, cx| on_change(&value, window, cx)),
                );
            }
            menu
        })
}
