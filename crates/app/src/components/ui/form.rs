//! ≈ `components/ui/form.tsx` (`FormItem`, `FormLabel`, `FormControl`, `FormDescription`,
//! `FormMessage`) e `components/ui/label.tsx`, máis as variantes de `components/ui/input.tsx`
//! que usan os formularios (`disabled`, `enableCopyButton`, `enablePasswordGenerator`).
//!
//! `FormControl` non ten pezas propias: o control vai directamente no `FormItem`.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{sonner, switch};
use crate::globals::{color, radius};

// --- form.tsx / label.tsx ---

/// `FormItem`: `space-y-3`, a todo o ancho como o `div` de Dokploy.
pub fn item() -> Div {
    div().flex().flex_col().gap_3().w_full().min_w_0()
}

/// `FormLabel` (`Label`): `flex items-center gap-2 text-sm leading-none font-medium`.
pub fn label(text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .text_sm()
        .line_height(relative(1.))
        .font_weight(FontWeight::MEDIUM)
        .child(text.into())
}

/// `FormLabel` co `HelpCircle` e o seu tooltip.
pub fn label_with_help(id: impl Into<ElementId>, text: impl Into<SharedString>, help: &'static str) -> Stateful<Div> {
    use gpui_kit::component::tooltip::Tooltip;
    label(text)
        .id(id.into())
        .gap_1()
        .child(icon(Lucide::CircleQuestionMark).text_color(color::muted_foreground()))
        .tooltip(move |window, cx| Tooltip::new(help).build(window, cx))
}

/// `FormDescription`: `text-sm text-muted-foreground`.
pub fn description(text: impl IntoElement) -> Div {
    div().text_sm().text_color(color::muted_foreground()).child(text)
}

/// `FormMessage`: `text-sm font-medium text-destructive`.
pub fn message(text: impl Into<SharedString>) -> Div {
    div()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(color::destructive())
        .child(text.into())
}

/// `FormItem` completo: `FormLabel`, control, `FormDescription` e `FormMessage` opcionais.
pub fn field(
    label_el: impl IntoElement,
    control: impl IntoElement,
    desc: Option<&'static str>,
    error: Option<SharedString>,
) -> Div {
    item()
        .child(label_el)
        .child(control)
        .when_some(desc, |el, d| el.child(description(d)))
        .when_some(error, |el, e| el.child(message(e)))
}

/// `FormItem` coa descrición antes do control (os formularios de swarm).
pub fn field_described(
    label_text: &'static str,
    desc: &'static str,
    control: impl IntoElement,
    error: Option<SharedString>,
) -> Div {
    item()
        .child(label(label_text))
        .child(description(desc))
        .child(control)
        .when_some(error, |el, e| el.child(message(e)))
}

/// `FormItem` cun `<Input>`: etiqueta, campo e mensaxe de erro.
pub fn text_field(title: impl Into<SharedString>, state: &Entity<InputState>, error: Option<&str>) -> Div {
    item()
        .child(label(title))
        .child(input(state))
        .when_some(error.map(str::to_string), |el, e| el.child(message(e)))
}

/// `FormItem className="flex flex-row items-center justify-between p-3 border rounded-lg shadow-xs"`
/// cun `Switch` á dereita.
pub fn switch_row(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    desc: impl IntoElement,
    checked: bool,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .p_3()
        .rounded(radius::lg())
        .border_1()
        .border_color(color::border())
        .shadow_sm()
        .child(div().flex().flex_col().gap_0p5().child(label(title)).child(description(desc)))
        .child(switch::switch(id, checked, disabled, on_click))
}

/// Variante de `switch_row` máis grande (`rounded-lg border p-4`, título `text-base`).
pub fn switch_card(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    desc: impl IntoElement,
    checked: bool,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .p_4()
        .rounded(radius::lg())
        .border_1()
        .border_color(color::border())
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(div().text_base().font_weight(FontWeight::MEDIUM).child(title.into()))
                .child(description(desc)),
        )
        .child(switch::switch(id, checked, disabled, on_click))
}

// --- input.tsx ---

/// Estado dun `<Input placeholder>`.
pub fn input_state(placeholder: impl Into<SharedString>, window: &mut Window, cx: &mut App) -> Entity<InputState> {
    let placeholder = placeholder.into();
    cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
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

/// Valor dun input (`field.value`).
pub fn value(state: &Entity<InputState>, cx: &App) -> String {
    state.read(cx).value().to_string()
}

/// Valor dun input sen espazos nos extremos.
pub fn value_trimmed(state: &Entity<InputState>, cx: &App) -> String {
    state.read(cx).value().trim().to_string()
}

/// Pon o valor dun input sen emitir `Change` (`form.reset` / `form.setValue`).
pub fn set_value(state: &Entity<InputState>, value: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    let value = value.into();
    state.update(cx, |s, cx| s.set_value(value, window, cx));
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

/// Botón secundario co `Clipboard` de `enableCopyButton` ("Value is copied to clipboard").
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

/// `<Input type="password" enablePasswordGenerator>`: ollo para amosar e botón que xera un contrasinal.
pub fn password_input(id: &'static str, state: &Entity<InputState>) -> Input {
    let target = state.clone();
    input(state).mask_toggle().suffix(
        div()
            .id(id)
            .cursor_pointer()
            .child(icon(Lucide::RefreshCcw).text_color(color::muted_foreground()))
            .on_click(move |_, window, cx| {
                let password = crate::utils::password::generate_password(20);
                target.update(cx, |s, cx| s.set_value(password, window, cx));
            }),
    )
}
