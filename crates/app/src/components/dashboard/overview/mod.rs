//! ≈ `apps/dokploy/src/components/dashboard/overview`

pub mod show_overview_backups;
pub mod show_overview_deployments;
pub mod show_overview_domains;
pub mod show_overview_services;

use gpui_kit::*;

use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::select::Select;
use crate::globals::color;

/// `flex items-center justify-center gap-2 py-16 text-muted-foreground` + `Loader2`.
pub fn loading_state(text: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .py_16()
        .text_color(color::muted_foreground())
        .child(icon(Lucide::LoaderCircle))
        .child(text)
}

/// `flex flex-col items-center justify-center gap-2 py-16 text-muted-foreground`.
pub fn empty_state(text: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .py_16()
        .text_color(color::muted_foreground())
        .child(text)
}

/// Pé de táboa de Services e Domains: total, "Rows per page", "Page x of y", Previous/Next.
pub fn pagination(
    total: String,
    page_size: Entity<Select>,
    page: usize,
    page_count: usize,
    on_previous: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_next: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .text_sm()
        .text_color(color::muted_foreground())
        .child(total)
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().whitespace_nowrap().child("Rows per page"))
                        .child(page_size),
                )
                .child(div().whitespace_nowrap().child(format!("Page {} of {page_count}", page + 1)))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            Button::new("page-previous")
                                .variant(Variant::Outline)
                                .size(Size::Sm)
                                .disabled(page == 0)
                                .on_click(on_previous)
                                .child(div().text_color(color::foreground()).child("Previous")),
                        )
                        .child(
                            Button::new("page-next")
                                .variant(Variant::Outline)
                                .size(Size::Sm)
                                .disabled(page + 1 >= page_count)
                                .on_click(on_next)
                                .child(div().text_color(color::foreground()).child("Next")),
                        ),
                ),
        )
}
