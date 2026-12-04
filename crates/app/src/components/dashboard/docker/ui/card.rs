//! ≈ `components/ui/card.tsx` e o patrón que repiten as páxinas de Dokploy:
//! `<Card className="bg-sidebar p-2.5 rounded-xl"><div className="rounded-xl bg-background shadow-md">`.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};

/// `<Card className="h-full bg-sidebar p-2.5 rounded-xl">` (ring-1 ring-foreground/10).
pub fn outer() -> Div {
    div()
        .w_full()
        .p_2p5()
        .rounded(radius::xl())
        .bg(color::sidebar())
        .border_1()
        .border_color(color::alpha(color::foreground(), 0.1))
        .text_sm()
}

/// `<div className="rounded-xl bg-background shadow-md">`
pub fn inner() -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(radius::xl())
        .bg(color::background())
        .shadow_md()
}

/// `<Card>` simple: `rounded-xl bg-card ring-1 ring-foreground/10 text-sm`.
pub fn card() -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(radius::xl())
        .bg(color::card())
        .border_1()
        .border_color(color::alpha(color::foreground(), 0.1))
        .text_sm()
}

/// `<CardTitle className="text-xl flex flex-row gap-2"><Icon className="size-6 text-muted-foreground" />`
pub fn title(lucide: Lucide, text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .text_xl()
        .font_weight(FontWeight::MEDIUM)
        .child(icon(lucide).size_6().text_color(color::muted_foreground()))
        .child(text.into())
}

/// `<CardDescription>`
pub fn description(text: impl Into<SharedString>) -> Div {
    div().text_sm().text_color(color::muted_foreground()).child(text.into())
}

/// `<CardHeader>` (p-6, gap-1.5) cun `CardAction` opcional á dereita.
pub fn header(title: Div, description: Div, action: Option<AnyElement>) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .p_6()
        .child(div().flex().flex_col().gap_1p5().child(title).child(description))
        .when_some(action, |el, action| el.child(action))
}

/// `<CardContent className="space-y-4 py-8 border-t px-3 sm:px-6">`
pub fn content() -> Div {
    div()
        .flex()
        .flex_col()
        .gap_4()
        .py_8()
        .px_6()
        .border_t_1()
        .border_color(color::border())
}

/// "Loading..." centrado (`min-h-[45vh]`).
pub fn loading(min_h: Pixels) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .min_h(min_h)
        .text_sm()
        .text_color(color::muted_foreground())
        .child("Loading...")
        .child(icon(Lucide::LoaderCircle))
}

/// Estado baleiro con borde discontinuo (`border-dashed p-8` + icona en círculo).
pub fn empty(lucide: Lucide, title: &'static str, text: &'static str, min_h: Pixels) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_4()
        .w_full()
        .min_h(min_h)
        .p_8()
        .rounded(radius::lg())
        .border_1()
        .border_dashed()
        .border_color(color::border())
        .child(
            div()
                .p_4()
                .rounded_full()
                .bg(color::muted())
                .child(icon(lucide).size_10().text_color(color::muted_foreground())),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(title))
                .child(
                    div()
                        .max_w(px(384.))
                        .text_center()
                        .text_sm()
                        .text_color(color::muted_foreground())
                        .child(text),
                ),
        )
}
