//! ≈ `components/ui/table.tsx`: `Table`, `TableHead`, `TableRow`, `TableCell`.
//! GPUI non ten `<table>`: cada fila é un `flex` e as columnas levan ancho propio.

use gpui_kit::*;
use gpui_kit::prelude::FluentBuilder as _;
use crate::globals::{color, radius};

/// Contedor con borde: `rounded-md border` + `w-full text-sm`.
pub fn table() -> Div {
    div()
        .flex()
        .flex_col()
        .w_full()
        .rounded(radius::md())
        .border_1()
        .border_color(color::border())
        .text_sm()
}

/// `TableRow`: `border-b hover:bg-muted/50` (a última fila do corpo sen borde).
pub fn row(id: impl Into<ElementId>, last: bool) -> Stateful<Div> {
    let row = div()
        .id(id.into())
        .flex()
        .items_center()
        .w_full()
        .hover(|s| s.bg(color::alpha(color::muted(), 0.5)));
    if last { row } else { row.border_b_1().border_color(color::border()) }
}

/// `TableHead`: `h-12 px-4 text-left align-middle font-medium whitespace-nowrap`.
pub fn head() -> Div {
    div()
        .flex()
        .items_center()
        .h_12()
        .px_4()
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .text_color(color::foreground())
}

/// `TableCell`: `p-4 align-middle`.
pub fn cell() -> Div {
    div().flex().items_center().p_4()
}

// --- Columnas con ancho (de Overview) ---


#[derive(Clone, Copy)]
pub enum Width {
    Flex(f32),
    Fixed(f32),
}

#[derive(Clone, Copy)]
pub struct Column {
    pub width: Width,
    /// `text-right`
    pub align_right: bool,
}

impl Column {
    pub const fn flex(weight: f32) -> Self {
        Self {
            width: Width::Flex(weight),
            align_right: false,
        }
    }

    pub const fn fixed(px: f32) -> Self {
        Self {
            width: Width::Fixed(px),
            align_right: false,
        }
    }

    pub const fn right(mut self) -> Self {
        self.align_right = true;
        self
    }
}

fn sized(col: &Column, el: Div) -> Div {
    let el = match col.width {
        Width::Flex(w) => el.flex_grow(w).flex_shrink(1.).flex_basis(relative(0.)),
        Width::Fixed(w) => el.flex_shrink_0().w(px(w)),
    };
    el.min_w_0()
        .flex()
        .items_center()
        .when(col.align_right, |el| el.justify_end())
}

/// `TableHeader > TableRow > TableHead`: `h-12 px-4 font-medium whitespace-nowrap text-foreground` + `border-b`.
pub fn column_header(columns: &[Column], cells: Vec<AnyElement>) -> Div {
    div()
        .flex()
        .w_full()
        .border_b_1()
        .border_color(color::border())
        .text_sm()
        .children(columns.iter().zip(cells).map(|(col, cell)| {
            sized(col, div())
                .h_12()
                .px_4()
                .font_weight(FontWeight::MEDIUM)
                .whitespace_nowrap()
                .text_color(color::foreground())
                .child(cell)
        }))
}

/// `TableRow > TableCell`: `border-b hover:bg-muted/50`, celas `p-4 whitespace-nowrap`.
/// A última fila non leva borde (`[&_tr:last-child]:border-0`).
pub fn column_row(id: impl Into<ElementId>, columns: &[Column], cells: Vec<AnyElement>, last: bool) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .w_full()
        .text_sm()
        .when(!last, |el| el.border_b_1().border_color(color::border()))
        .hover(|s| s.bg(color::alpha(color::muted(), 0.5)))
        .children(
            columns
                .iter()
                .zip(cells)
                .map(|(col, cell)| sized(col, div()).p_4().whitespace_nowrap().overflow_hidden().child(cell)),
        )
}

/// Fila que ocupa todas as columnas (`<TableCell colSpan>`), p.ex. o estado baleiro.
pub fn full_row(child: impl IntoElement) -> Div {
    div().w_full().p_4().text_sm().child(child)
}
