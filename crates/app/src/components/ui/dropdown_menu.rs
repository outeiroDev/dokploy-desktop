//! ≈ `components/ui/dropdown-menu.tsx`: panel, etiqueta e elementos.
//! O estado (aberto/pechado) vive na vista que o usa; `popover_below` pinta o panel
//! por riba do resto (`deferred` + `anchored`) colgado do borde inferior do disparador.

use gpui_kit::*;

use crate::globals::{color, radius};

/// `DropdownMenuContent`: `min-w-32 rounded-lg bg-popover p-1 shadow-md ring-1 ring-foreground/10`.
pub fn content() -> Div {
    div()
        .flex()
        .flex_col()
        .min_w_32()
        .p_1()
        .rounded(radius::lg())
        .bg(color::card())
        .text_color(color::foreground())
        .shadow_md()
        .border_1()
        .border_color(color::alpha(color::foreground(), 0.1))
}

/// `DropdownMenuLabel`: `px-1.5 py-1 text-xs font-medium text-muted-foreground`.
pub fn label(text: impl Into<SharedString>) -> Div {
    div()
        .px_1p5()
        .py_1()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(color::muted_foreground())
        .truncate()
        .child(text.into())
}

/// `DropdownMenuItem`: `flex items-center gap-1.5 rounded-md px-1.5 py-1 text-sm focus:bg-accent`.
pub fn item(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .gap_1p5()
        .px_1p5()
        .py_1()
        .rounded(radius::md())
        .text_sm()
        .cursor_pointer()
        .hover(|s| s.bg(color::secondary()))
}

/// Coloca `content` debaixo do disparador. Debe ser fillo dun contedor `relative`.
/// `align_end`: o borde dereito do panel aliñado co do disparador (`align="end"`).
pub fn popover_below(align_end: bool, content: impl IntoElement) -> impl IntoElement {
    let corner = div().absolute().top_full().size_0();
    let corner = if align_end { corner.right_0() } else { corner.left_0() };
    corner.child(
        deferred(
            anchored()
                .anchor(if align_end { Anchor::TopRight } else { Anchor::TopLeft })
                .snap_to_window_with_margin(px(8.))
                .child(div().mt_1().child(content)),
        )
        .with_priority(1),
    )
}
