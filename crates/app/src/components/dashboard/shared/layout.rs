//! ≈ pezas de maquetación que repiten as tarxetas de `application/advanced`, `patches` e
//! as listas de settings (registry, destinations): `<Card className="bg-background">`,
//! filas `border rounded-lg p-4`, estados baleiros e texto con `<strong>`.

use gpui_kit::*;

use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::card;
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};

/// `<Card className="bg-background">`
pub fn card() -> Div {
    card::card().bg(color::background()).w_full()
}

/// `CardHeader` con `CardTitle className="text-xl"` + `CardDescription`.
pub fn header_text(title: impl IntoElement, description: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1p5()
        .min_w_0()
        .child(div().text_xl().font_weight(FontWeight::MEDIUM).child(title))
        .child(card::description(description))
}

/// Estado baleiro das listas (`Rss`, `Split`, `LockKeyhole`, `Package` + texto + botón).
pub fn empty_state(glyph: Lucide, text: &'static str, action: Option<AnyElement>) -> Div {
    div()
        .flex()
        .flex_col()
        .w_full()
        .items_center()
        .justify_center()
        .gap_3()
        .pt_10()
        .child(icon(glyph).size_8().text_color(color::muted_foreground()))
        .child(div().text_base().text_color(color::muted_foreground()).child(text))
        .children(action)
}

/// Unha columna `flex flex-col gap-1` co título `font-medium` e o valor `text-sm text-muted-foreground`.
pub fn detail(title: &'static str, value: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .min_w(px(120.))
        .child(div().font_weight(FontWeight::MEDIUM).child(title))
        .child(div().text_sm().text_color(color::muted_foreground()).child(value.into()))
}

/// Fila dunha lista de elementos (`flex justify-between gap-10 border rounded-lg p-4`).
pub fn list_row(details: impl IntoIterator<Item = Div>, actions: impl IntoElement) -> Div {
    div()
        .flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap_10()
        .p_4()
        .rounded(radius::lg())
        .border_1()
        .border_color(color::border())
        .child(div().flex().flex_wrap().gap_8().children(details))
        .child(div().flex().flex_row().gap_4().child(actions))
}

/// Botón de editar dunha fila: `ghost size=icon` con `PenBoxIcon size-3.5 text-primary group-hover:text-blue-500`.
pub fn edit_button(id: impl Into<ElementId>) -> Button {
    Button::new(id)
        .variant(Variant::Ghost)
        .size(Size::Icon)
        .child(icon(Lucide::SquarePen).size_3p5().text_color(color::primary()))
}

/// Botón de borrar dunha fila: `ghost size=icon` con `Trash2 size-4 text-primary group-hover:text-red-500`.
pub fn delete_button(id: impl Into<ElementId>) -> Button {
    Button::new(id)
        .variant(Variant::Ghost)
        .size(Size::Icon)
        .child(crate::components::ui::icon::trash_2().text_color(color::primary()))
}

/// Liña de botóns do pé dun formulario: `flex justify-end gap-2`.
pub fn footer() -> Div {
    div().flex().justify_end().gap_2().w_full()
}

/// Texto con partes en negra (`<strong>`) dentro dun parágrafo: `(texto, negra)`.
pub fn rich(parts: &[(&str, bool)]) -> StyledText {
    let mut text = String::new();
    let mut highlights = Vec::new();
    for (part, bold) in parts {
        let start = text.len();
        text.push_str(part);
        if *bold {
            highlights.push((
                start..text.len(),
                HighlightStyle {
                    font_weight: Some(FontWeight::BOLD),
                    ..Default::default()
                },
            ));
        }
    }
    StyledText::new(text).with_highlights(highlights)
}
