//! ≈ `components/ui/table.tsx`: táboa con columnas de ancho proporcional.

use gpui_kit::*;

use crate::globals::color;

/// `<TableHead>`: `h-12 px-4 text-left font-medium whitespace-nowrap text-foreground`.
pub fn head(text: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .h_12()
        .px_4()
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .text_color(color::foreground())
        .child(text)
}

/// `<TableCell>`: `p-4 align-middle whitespace-nowrap`.
pub fn cell(content: impl IntoElement) -> Div {
    div().flex().items_center().p_4().whitespace_nowrap().min_w_0().child(content)
}

/// `<TableRow>`: `border-b hover:bg-muted/50`.
pub fn row() -> Div {
    div()
        .flex()
        .w_full()
        .border_b_1()
        .border_color(color::border())
        .hover(|s| s.bg(color::alpha(color::muted(), 0.5)))
}
