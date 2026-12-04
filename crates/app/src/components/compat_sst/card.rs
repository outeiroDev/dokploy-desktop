//! ≈ `components/ui/card.tsx`.

use gpui_kit::*;

use crate::globals::{color, radius};

/// `<Card>`: `flex flex-col rounded-xl bg-card text-sm ring-1 ring-foreground/10`.
pub fn card() -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(radius::xl())
        .bg(color::card())
        .text_sm()
        .text_color(color::foreground())
        .border_1()
        .border_color(color::alpha(color::foreground(), 0.1))
}

/// `<CardHeader>`: `grid gap-1.5 p-6`.
pub fn header() -> Div {
    div().flex().flex_col().gap_1p5().p_6()
}

/// `<CardTitle className="text-xl">` (o tamaño que usan as páxinas do dashboard).
pub fn title(text: impl IntoElement) -> Div {
    div().text_xl().font_weight(FontWeight::MEDIUM).child(text)
}

/// `<CardDescription>`: `text-sm text-muted-foreground`.
pub fn description(text: impl IntoElement) -> Div {
    div().text_sm().text_color(color::muted_foreground()).child(text)
}

/// `<CardContent>`: `p-6 pt-0`.
pub fn content() -> Div {
    div().px_6().pb_6()
}

/// Envoltorio das páxinas: `<Card className="bg-sidebar p-1.5 sm:p-2.5 rounded-xl">`
/// cun `<div className="rounded-xl bg-background shadow-md">` dentro.
pub fn page(inner: impl IntoElement) -> Div {
    card()
        .w_full()
        .bg(color::sidebar())
        .p_2p5()
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .rounded(radius::xl())
                .bg(color::background())
                .shadow_md()
                .child(inner),
        )
}
