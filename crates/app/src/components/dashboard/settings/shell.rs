//! A tarxeta que repiten as páxinas de settings de Dokploy:
//!
//! ```tsx
//! <Card className="h-full bg-sidebar p-1.5 sm:p-2.5 rounded-xl max-w-5xl mx-auto">
//!   <div className="rounded-xl bg-background shadow-md">
//!     <CardHeader>
//!       <CardTitle className="text-xl flex flex-row gap-2"><Icon className="size-6 text-muted-foreground self-center" />…</CardTitle>
//!       <CardDescription>…</CardDescription>
//!     </CardHeader>
//!     <CardContent className="px-3 sm:px-6 space-y-2 py-8 border-t">…</CardContent>
//! ```

use gpui_kit::*;

use crate::components::ui::card;
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::color;

/// `max-w-5xl` (64rem).
pub fn max_w_5xl() -> Rems {
    rems(64.)
}

/// `Card bg-sidebar p-2.5 rounded-xl mx-auto` + `rounded-xl bg-background shadow-md` dentro.
pub fn settings_card(max_w: Rems, inner: impl IntoElement) -> Div {
    div()
        .w_full()
        .child(card::sidebar_card().max_w(max_w).mx_auto().child(card::inner().child(inner)))
}

/// `CardTitle className="text-xl flex flex-row gap-2"` coa icona `size-6 text-muted-foreground`.
pub fn title(glyph: Lucide, text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .text_xl()
        .font_weight(FontWeight::MEDIUM)
        .child(icon(glyph).size_6().text_color(color::muted_foreground()))
        .child(text.into())
}

/// `CardHeader` co título e a descrición.
pub fn header(glyph: Lucide, text: impl Into<SharedString>, description: impl Into<SharedString>) -> Div {
    card::card_header()
        .child(title(glyph, text))
        .child(card::description(description.into()))
}

/// `CardContent className="px-6 py-8 border-t"`.
pub fn content() -> Div {
    div()
        .flex()
        .flex_col()
        .px_6()
        .py_8()
        .border_t_1()
        .border_color(color::border())
}

/// "Loading..." co spinner (`min-h-[25vh]`).
pub fn loading(min_h: Pixels) -> Div {
    div()
        .flex()
        .flex_row()
        .gap_2()
        .items_center()
        .justify_center()
        .min_h(min_h)
        .text_sm()
        .text_color(color::muted_foreground())
        .child("Loading...")
        .child(
            icon(Lucide::LoaderCircle).with_animation(
                "settings-loading",
                Animation::new(std::time::Duration::from_secs(1)).repeat(),
                |icon, delta| icon.rotate(percentage(delta)),
            ),
        )
}

/// Estado baleiro: icona `size-8` e texto `text-base text-muted-foreground`.
pub fn empty(glyph: Lucide, text: impl Into<SharedString>, min_h: Pixels) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        .min_h(min_h)
        .child(icon(glyph).size_8().text_color(color::muted_foreground()))
        .child(div().text_base().text_color(color::muted_foreground()).child(text.into()))
}

/// `toast.error(message)` / `error.message` dunha mutation.
pub use crate::components::dashboard::project::form::error_message;
