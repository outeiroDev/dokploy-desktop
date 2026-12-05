//! ≈ `components/ui/card.tsx`.

use gpui_kit::*;

use crate::globals::{color, radius};

/// `Card`: `flex flex-col rounded-xl bg-card text-sm ring-1 ring-foreground/10`.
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

/// O envoltorio que usan as páxinas do dashboard:
/// `<Card className="bg-sidebar p-2.5 rounded-xl"><div className="rounded-xl bg-background shadow-md">`.
pub fn page_shell(content: impl IntoElement) -> Div {
    card().bg(color::sidebar()).p_2p5().child(
        div()
            .flex()
            .flex_col()
            .flex_1()
            .rounded(radius::xl())
            .bg(color::background())
            .shadow_md()
            .child(content),
    )
}

/// `CardDescription`: `text-sm text-muted-foreground`.
pub fn description(text: impl IntoElement) -> Div {
    div().text_sm().text_color(color::muted_foreground()).child(text)
}

/// `CardHeader`: `grid auto-rows-min items-start gap-1.5 p-6`.
pub fn card_header() -> Div {
    div().flex().flex_col().gap_1p5().p_6()
}

/// `CardTitle`: `text-base leading-snug font-medium`.
pub fn card_title(text: impl Into<SharedString>) -> Div {
    div().text_base().font_weight(FontWeight::MEDIUM).child(text.into())
}

/// `<CardTitle className="text-xl">`: o título das tarxetas de páxina do dashboard.
pub fn title_xl(text: impl IntoElement) -> Div {
    div().text_xl().font_weight(FontWeight::MEDIUM).child(text)
}

/// `CardContent`: `p-6 pt-0`.
pub fn card_content() -> Div {
    div().p_6().pt_0()
}

/// `Card`: `flex flex-col rounded-xl bg-card text-sm ring-1 ring-foreground/10`, aquí con `bg-sidebar p-2.5`.
pub fn sidebar_card() -> Div {
    div()
        .flex()
        .flex_col()
        .w_full()
        .p_2p5()
        .rounded(radius::xl())
        .bg(color::sidebar())
        .border_1()
        .border_color(color::alpha(color::foreground(), 0.1))
        .text_sm()
}

/// O contido da tarxeta: `rounded-xl bg-background shadow-md`.
pub fn inner() -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(radius::xl())
        .bg(color::background())
        .shadow_md()
}
