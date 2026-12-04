//! ≈ `components/ui/table.tsx` + o patrón de `@tanstack/react-table` das páxinas
//! (cabeceiras ordenables, paxinación "Page x of y" + Previous/Next).
//!
//! GPUI non ten `display: table`: cada columna declara o seu ancho (`flex` ou fixo)
//! e cabeceira e filas usan os mesmos anchos.

use std::cmp::Ordering;
use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};

#[derive(Clone, Copy)]
pub enum Width {
    /// Reparte o espazo que sobra (proporción).
    Flex(f32),
    /// Ancho fixo en px.
    Fixed(f32),
}

#[derive(Clone, Copy)]
pub struct Column {
    pub title: &'static str,
    pub width: Width,
    pub sortable: bool,
    pub align_right: bool,
}

impl Column {
    pub const fn new(title: &'static str, width: Width) -> Self {
        Self {
            title,
            width,
            sortable: true,
            align_right: false,
        }
    }

    pub const fn plain(title: &'static str, width: Width) -> Self {
        Self {
            title,
            width,
            sortable: false,
            align_right: false,
        }
    }

    pub const fn right(mut self) -> Self {
        self.align_right = true;
        self
    }
}

/// Estado de ordenación + paxinación (`SortingState` + `PaginationState`).
#[derive(Clone, Copy)]
pub struct TableState {
    pub sort: Option<(usize, bool)>,
    pub page: usize,
    pub page_size: usize,
}

impl TableState {
    pub fn new(sort: Option<(usize, bool)>, page_size: usize) -> Self {
        Self {
            sort,
            page: 0,
            page_size,
        }
    }

    /// `column.toggleSorting(column.getIsSorted() === "asc")`: asc → desc → asc.
    pub fn toggle_sort(&mut self, column: usize) {
        self.sort = match self.sort {
            Some((c, false)) if c == column => Some((c, true)),
            _ => Some((column, false)),
        };
    }

    /// Ordena `rows` coa columna activa usando `cmp(col, a, b)`.
    pub fn sort<T>(&self, rows: &mut [T], cmp: impl Fn(usize, &T, &T) -> Ordering) {
        if let Some((col, desc)) = self.sort {
            rows.sort_by(|a, b| {
                let o = cmp(col, a, b);
                if desc { o.reverse() } else { o }
            });
        }
    }

    pub fn page_count(&self, len: usize) -> usize {
        len.div_ceil(self.page_size).max(1)
    }

    /// Rango da páxina actual (axusta a páxina se quedou fóra).
    pub fn range(&mut self, len: usize) -> std::ops::Range<usize> {
        self.page = self.page.min(self.page_count(len) - 1);
        let start = self.page * self.page_size;
        start..(start + self.page_size).min(len)
    }
}

fn sized(el: Div, width: Width) -> Div {
    match width {
        Width::Flex(f) => el.flex_grow(f).flex_basis(px(0.)).flex_shrink(1.).min_w(px(80. * f)),
        Width::Fixed(w) => el.flex_shrink_0().w(px(w)),
    }
}

type SortHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// `<TableHeader>`: `h-12 px-4 font-medium`; as ordenables son un botón ghost con `ArrowUpDown`.
pub fn header(columns: &[Column], on_sort: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Div {
    let on_sort: SortHandler = Rc::new(on_sort);
    div()
        .flex()
        .items_center()
        .border_b_1()
        .border_color(color::border())
        .children(columns.iter().enumerate().map(|(i, col)| {
            let cell = sized(div().flex().items_center().h_12().px_4(), col.width)
                .when(col.align_right, |el| el.justify_end())
                .font_weight(FontWeight::MEDIUM)
                .whitespace_nowrap();
            if col.sortable {
                let on_sort = on_sort.clone();
                cell.child(
                    div().ml(px(-12.)).child(
                        Button::new(SharedString::from(format!("sort-{}", col.title)))
                            .variant(Variant::Ghost)
                            .size(Size::Sm)
                            .on_click(move |_, window, cx| on_sort(&i, window, cx))
                            .child(col.title)
                            .child(icon(Lucide::ArrowUpDown)),
                    ),
                )
            } else {
                cell.child(col.title)
            }
        }))
}

/// `<TableRow>` con `<TableCell>` (`p-4`), `hover:bg-muted/50`, `border-b`.
pub fn row(id: impl Into<ElementId>, columns: &[Column], cells: Vec<AnyElement>, last: bool) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .when(!last, |el| el.border_b_1().border_color(color::border()))
        .hover(|s| s.bg(color::alpha(color::muted(), 0.5)))
        .children(columns.iter().zip(cells).map(|(col, cell)| {
            sized(div().flex().items_center().min_w_0().p_4(), col.width)
                .when(col.align_right, |el| el.justify_end())
                .child(cell)
        }))
}

/// Fila única de mensaxe (`h-24 text-center text-muted-foreground`).
pub fn message_row(text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .h_24()
        .text_color(color::muted_foreground())
        .child(text.into())
}

/// `<div className="rounded-md border overflow-x-auto"><Table>`
pub fn table(header: Div, body: Vec<AnyElement>) -> Div {
    div()
        .flex()
        .flex_col()
        .w_full()
        .rounded(radius::md())
        .border_1()
        .border_color(color::border())
        .text_sm()
        .child(header)
        .children(body)
}

/// "Page x of y" + Previous / Next (só se hai máis dunha páxina).
pub fn pagination(
    id: &'static str,
    state: TableState,
    len: usize,
    on_page: impl Fn(&usize, &mut Window, &mut App) + 'static,
) -> Option<Div> {
    let pages = state.page_count(len);
    if pages <= 1 {
        return None;
    }
    let on_page = Rc::new(on_page);
    let (prev, next) = (on_page.clone(), on_page);
    let page = state.page;
    Some(
        div()
            .flex()
            .items_center()
            .justify_end()
            .gap_4()
            .child(
                div()
                    .text_sm()
                    .text_color(color::muted_foreground())
                    .child(format!("Page {} of {pages}", page + 1)),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new(SharedString::from(format!("{id}-prev")))
                            .variant(Variant::Outline)
                            .size(Size::Sm)
                            .disabled(page == 0)
                            .on_click(move |_, window, cx| prev(&(page.saturating_sub(1)), window, cx))
                            .child("Previous"),
                    )
                    .child(
                        Button::new(SharedString::from(format!("{id}-next")))
                            .variant(Variant::Outline)
                            .size(Size::Sm)
                            .disabled(page + 1 >= pages)
                            .on_click(move |_, window, cx| next(&(page + 1), window, cx))
                            .child("Next"),
                    ),
            ),
    )
}

/// `parseSize` de Dokploy: "36.08GB" → bytes (para ordenar).
pub fn parse_size(size: &str) -> f64 {
    let s = size.trim();
    let split = s.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(s.len());
    let (num, unit) = s.split_at(split);
    let Ok(n) = num.trim().parse::<f64>() else { return -1. };
    let mult = match unit.trim().to_ascii_lowercase().as_str() {
        "kb" => 1e3,
        "mb" => 1e6,
        "gb" => 1e9,
        "tb" => 1e12,
        _ => 1.,
    };
    n * mult
}

#[cfg(test)]
mod tests {
    use super::{TableState, parse_size};

    #[test]
    fn sizes_and_paging() {
        assert_eq!(parse_size("2GB"), 2e9);
        assert_eq!(parse_size("512kB"), 512e3);
        assert_eq!(parse_size(""), -1.);
        let mut s = TableState::new(None, 10);
        s.page = 5;
        assert_eq!(s.range(25), 20..25);
        s.toggle_sort(1);
        assert_eq!(s.sort, Some((1, false)));
        s.toggle_sort(1);
        assert_eq!(s.sort, Some((1, true)));
    }
}
