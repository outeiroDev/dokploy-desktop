//! ≈ `components/shared/alert-block.tsx` (variantes escuras: `bg-<cor>-950 text-<cor>-400`).

use gpui_kit::*;

use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};

#[derive(Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // as catro variantes de Dokploy; aínda non se usan todas
pub enum AlertType {
    Info,
    Success,
    Warning,
    Error,
}

pub fn alert_block(kind: AlertType, content: impl IntoElement) -> Div {
    let (bg, fg, glyph) = match kind {
        AlertType::Info => (color::blue_950(), color::blue_400(), Lucide::Info),
        AlertType::Success => (color::green_950(), color::green_400(), Lucide::CircleCheck),
        AlertType::Warning => (color::orange_950(), color::orange_400(), Lucide::CircleAlert),
        AlertType::Error => (color::red_950(), color::red_400(), Lucide::TriangleAlert),
    };
    div()
        .flex()
        .items_start()
        .gap_4()
        .p_2()
        .rounded(radius::lg())
        .bg(bg)
        .text_color(fg)
        .child(div().flex_shrink_0().mt_0p5().child(icon(glyph).size_6()))
        .child(div().flex_1().min_w_0().text_sm().child(content))
}

/// Aviso amarelo (`bg-yellow-950 text-yellow-400`) que Dokploy pinta á man en varias tarxetas.
pub fn yellow_warning(text: impl Into<SharedString>, icon_size: Pixels) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .p_2()
        .rounded(radius::lg())
        .bg(rgb(0x432004))
        .text_color(rgb(0xfdc700))
        .child(icon(Lucide::TriangleAlert).size(icon_size).flex_shrink_0())
        .child(div().text_xs().child(text.into()))
}
