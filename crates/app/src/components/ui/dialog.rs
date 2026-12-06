//! ≈ `components/ui/dialog.tsx`: `DialogHeader` (`DialogTitle` + `DialogDescription`).
//! O diálogo en si é `window.open_dialog` de gpui-kit.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::globals::color;

/// `DialogHeader`: `DialogTitle` (`text-lg font-semibold`) e `DialogDescription` opcional
/// (`text-sm text-muted-foreground`).
pub fn header(title: impl Into<SharedString>, desc: Option<SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(title.into()))
        .when_some(desc, |el, d| {
            el.child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::NORMAL)
                    .text_color(color::muted_foreground())
                    .child(d),
            )
        })
}
