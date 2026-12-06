//! ≈ `export-import/passphrase-fields.tsx`: contrasinal do ficheiro exportado.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::form;
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::color;
use crate::utils::password::generate_password;

pub const MIN_PASSPHRASE_LENGTH: usize = 12;

/// `isPassphraseValid`
pub fn is_valid(value: &str, confirm: &str) -> bool {
    value.chars().count() >= MIN_PASSPHRASE_LENGTH && value == confirm
}

/// Campo de contrasinal (`type="password"`), con botón de copiar opcional.
pub fn passphrase_input(state: &Entity<InputState>, copyable: bool) -> Input {
    let target = state.clone();
    Input::new(state).h_10().mask_toggle().when(copyable, |input| {
        input.suffix(
            div()
                .id("copy-passphrase")
                .cursor_pointer()
                .child(icon(Lucide::Clipboard).text_color(color::muted_foreground()))
                .on_click(move |_, _, cx| {
                    let value = target.read(cx).value().to_string();
                    cx.write_to_clipboard(ClipboardItem::new_string(value));
                }),
        )
    })
}

/// `PassphraseField`: etiqueta (con acción opcional á dereita), campo e erro.
pub fn passphrase_field(
    label: impl Into<SharedString>,
    action: Option<AnyElement>,
    input: Input,
    error: Option<SharedString>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(form::label(label))
                .children(action),
        )
        .child(input)
        .when_some(error, |el, e| el.child(form::message(e)))
}

/// `PassphraseFields`: contrasinal (con "Generate" e copiar) e confirmación.
pub fn passphrase_fields(value: &Entity<InputState>, confirm: &Entity<InputState>, cx: &App) -> Div {
    let (v, c) = (value.read(cx).value().to_string(), confirm.read(cx).value().to_string());
    let len = v.chars().count();
    let generate = {
        let (value, confirm) = (value.clone(), confirm.clone());
        Button::new("generate-passphrase")
            .variant(Variant::Ghost)
            .size(Size::Sm)
            .h_auto()
            .gap_1()
            .px_2()
            .py_1()
            .text_xs()
            .on_click(move |_, window, cx| {
                let generated = generate_password(24);
                value.update(cx, |s, cx| s.set_value(generated.clone(), window, cx));
                confirm.update(cx, |s, cx| s.set_value(generated.clone(), window, cx));
            })
            .child(icon(Lucide::WandSparkles).size_3())
            .child("Generate")
    };
    div()
        .flex()
        .flex_col()
        .gap_4()
        .child(passphrase_field(
            format!("Passphrase (min. {MIN_PASSPHRASE_LENGTH} characters)"),
            Some(generate.into_any_element()),
            passphrase_input(value, true),
            (len > 0 && len < MIN_PASSPHRASE_LENGTH)
                .then(|| format!("Passphrase must be at least {MIN_PASSPHRASE_LENGTH} characters").into()),
        ))
        .child(passphrase_field(
            "Confirm passphrase",
            None,
            passphrase_input(confirm, false),
            (!c.is_empty() && c != v).then(|| "Passphrases don't match".into()),
        ))
}

#[cfg(test)]
mod tests {
    use super::is_valid;

    #[test]
    fn passphrase_rules() {
        assert!(is_valid("123456789012", "123456789012"));
        assert!(!is_valid("12345678901", "12345678901"));
        assert!(!is_valid("123456789012", "123456789013"));
    }
}
