//! Pezas de formulario que usan as páxinas de bases de datos: ≈ `components/ui/form.tsx`
//! (`FormLabel`, `FormDescription`, `FormMessage`), `components/ui/input.tsx` con
//! `disabled`/`enableCopyButton` e `components/shared/toggle-visibility-input.tsx`.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};

/// `FormLabel` / `Label`: `text-sm font-medium`.
pub fn label(text: impl Into<SharedString>) -> Div {
    div().text_sm().font_weight(FontWeight::MEDIUM).child(text.into())
}

/// `FormDescription`: `text-sm text-muted-foreground`.
pub fn description(text: impl Into<SharedString>) -> Div {
    div().text_sm().text_color(color::muted_foreground()).child(text.into())
}

/// `FormMessage`: `text-sm text-destructive`.
pub fn message(text: impl Into<SharedString>) -> Div {
    div().text_sm().text_color(color::destructive()).child(text.into())
}

/// `FormItem`: etiqueta, control, descrición opcional e erro opcional (`grid gap-2`).
pub fn item(
    label_el: impl IntoElement,
    control: impl IntoElement,
    desc: Option<&'static str>,
    error: Option<SharedString>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(label_el)
        .child(control)
        .when_some(desc, |el, d| el.child(description(d)))
        .when_some(error, |el, e| el.child(message(e)))
}

/// `<Input>`: `h-10 w-full rounded-lg border-input dark:bg-input/30 px-3 text-sm`.
pub fn input(state: &Entity<InputState>) -> Input {
    Input::new(state)
        .h_10()
        .w_full()
        .rounded(radius::lg())
        .border_color(color::input())
        .bg(color::alpha(color::input(), 0.3))
        .text_sm()
}

/// `<Input disabled value>`: só lectura (`disabled:opacity-50 dark:disabled:bg-input/80`).
/// `masked` pinta puntos como `type="password"`.
pub fn disabled_input(value: impl Into<SharedString>, masked: bool) -> Div {
    let value: SharedString = value.into();
    let text: SharedString = if masked {
        "•".repeat(value.chars().count().min(32)).into()
    } else {
        value
    };
    div()
        .flex()
        .items_center()
        .h_10()
        .w_full()
        .min_w_0()
        .px_3()
        .rounded(radius::lg())
        .border_1()
        .border_color(color::input())
        .bg(color::alpha(color::input(), 0.8))
        .opacity(0.5)
        .text_sm()
        .child(div().flex_1().min_w_0().truncate().child(text))
}

/// Botón secundario co `Clipboard` que copia `value` ("Value is copied to clipboard").
pub fn copy_button(id: impl Into<ElementId>, value: impl Into<SharedString>) -> Button {
    let value: SharedString = value.into();
    Button::new(id)
        .variant(Variant::Secondary)
        .on_click(move |_, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(value.to_string()));
            sonner::success("Value is copied to clipboard", None, cx);
        })
        .child(icon(Lucide::Clipboard).text_color(color::muted_foreground()))
}

/// `<Input enableCopyButton disabled value>`
pub fn copy_input(id: impl Into<ElementId>, value: impl Into<SharedString>) -> Div {
    let value: SharedString = value.into();
    div()
        .flex()
        .w_full()
        .items_center()
        .gap_2()
        .child(disabled_input(value.clone(), false))
        .child(copy_button(id, value))
}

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

/// `<Select disabled>` de só lectura (o "Sqld Node" de libsql).
pub fn disabled_select(value: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_1p5()
        .h_10()
        .w_full()
        .py_2()
        .pr_2()
        .pl_2p5()
        .rounded(radius::lg())
        .border_1()
        .border_color(color::input())
        .bg(color::alpha(color::input(), 0.3))
        .opacity(0.5)
        .text_sm()
        .child(value.into())
        .child(icon(Lucide::ChevronDown).text_color(color::muted_foreground()))
}

/// Valor dun `InputState` como `String`.
pub fn value(state: &Entity<InputState>, cx: &App) -> String {
    state.read(cx).value().to_string()
}

/// `z.preprocess(parseInt).number().gte(0).lte(65535).nullable()` dos portos externos:
/// baleiro ou non numérico → `None`; fóra de rango → erro.
pub fn parse_port(raw: &str) -> Result<Option<u16>, &'static str> {
    let digits: String = raw.trim().chars().take_while(|c| c.is_ascii_digit() || *c == '-').collect();
    match digits.parse::<i64>() {
        Err(_) => Ok(None),
        Ok(n) if (0..=65535).contains(&n) => Ok(Some(n as u16)),
        Ok(_) => Err("Range must be 0 - 65535"),
    }
}

#[cfg(test)]
mod tests {
    use super::parse_port;

    #[test]
    fn ports_like_zod() {
        assert_eq!(parse_port(""), Ok(None));
        assert_eq!(parse_port("abc"), Ok(None));
        assert_eq!(parse_port("5432"), Ok(Some(5432)));
        assert_eq!(parse_port("5432abc"), Ok(Some(5432)));
        assert_eq!(parse_port("70000"), Err("Range must be 0 - 65535"));
        assert_eq!(parse_port("-1"), Err("Range must be 0 - 65535"));
    }
}
