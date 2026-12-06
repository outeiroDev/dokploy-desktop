//! ≈ `components/ui/tooltip.tsx`: as iconas de axuda cun `Tooltip` que acompañan
//! etiquetas e títulos dos formularios.

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;

use crate::components::ui::icon::{Lucide, icon};
use crate::globals::color;

/// `<HelpCircle className="size-4 text-muted-foreground" />` co texto nun tooltip.
pub fn help(id: impl Into<ElementId>, text: &'static str) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .cursor_pointer()
        .text_color(color::muted_foreground())
        .hover(|s| s.text_color(color::foreground()))
        .child(icon(Lucide::CircleQuestionMark))
        .tooltip(move |window, cx| Tooltip::new(text).build(window, cx))
}

/// `<Info className="size-4 text-muted-foreground" />` co texto nun tooltip.
pub fn info(id: impl Into<ElementId>, text: &'static str) -> Stateful<Div> {
    div()
        .id(id.into())
        .cursor_default()
        .child(icon(Lucide::Info).text_color(color::muted_foreground()))
        .tooltip(move |window, cx| Tooltip::new(text).build(window, cx))
}
