//! ≈ `components/dashboard/requests/status-request-filter.tsx` (`DataTableFacetedFilter`):
//! botón con borde descontinuo e un `Command` con checkboxes dentro dun popover.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::popover::Popover;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::requests_table::RequestsTable;
use crate::components::ui::badge::{self, Variant as BadgeVariant};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::separator;
use crate::globals::{color, radius};

pub struct FilterOption {
    pub label: &'static str,
    pub value: &'static str,
    pub icon: Lucide,
}

/// `priorities` de `requests-table.tsx`.
pub const PRIORITIES: [FilterOption; 5] = [
    FilterOption {
        label: "100 - 199",
        value: "info",
        icon: Lucide::Info,
    },
    FilterOption {
        label: "200 - 299",
        value: "success",
        icon: Lucide::CircleCheck,
    },
    FilterOption {
        label: "300 - 399",
        value: "redirect",
        icon: Lucide::TrendingUp,
    },
    FilterOption {
        label: "400 - 499",
        value: "client",
        icon: Lucide::Globe,
    },
    FilterOption {
        label: "500 - 599",
        value: "server",
        icon: Lucide::Server,
    },
];

/// `<Badge variant="secondary" className="rounded-sm px-1 font-normal">`
fn small_badge(label: impl Into<SharedString>) -> Div {
    badge::badge(BadgeVariant::Secondary, label)
        .rounded(radius::sm())
        .px_1()
        .font_weight(FontWeight::NORMAL)
}

pub fn faceted_filter(
    title: &'static str,
    table: Entity<RequestsTable>,
    search: Entity<InputState>,
    selected: &[String],
    viewport_width: f32,
) -> Popover {
    let count = selected.len();
    let trigger = Button::new("status-filter")
        .variant(Variant::Outline)
        .size(Size::Sm)
        .h_8()
        .border_dashed()
        .child(div().mr_2().child(icon(Lucide::CirclePlus)))
        .child(title)
        .when(count > 0, |el| {
            el.child(separator::vertical().mx_2().h_4())
                // `lg:hidden` / `hidden lg:flex`
                .when(viewport_width < 1024., |el| el.child(small_badge(count.to_string())))
                .when(viewport_width >= 1024., |el| {
                    el.child(div().flex().gap_1().map(|row| {
                        if count > 2 {
                            row.child(small_badge(format!("{count} selected")))
                        } else {
                            row.children(
                                PRIORITIES
                                    .iter()
                                    .filter(|o| selected.iter().any(|s| s == o.value))
                                    .map(|o| small_badge(o.label)),
                            )
                        }
                    }))
                })
        });

    Popover::new("status-filter-popover")
        .anchor(Anchor::TopLeft)
        .trigger(trigger)
        .p_0()
        .w(px(200.))
        .content(move |_, _, cx| {
            let selected = table.read(cx).status_filter.clone();
            let query = search.read(cx).value().to_lowercase();
            let options: Vec<&FilterOption> =
                PRIORITIES.iter().filter(|o| o.label.to_lowercase().contains(&query)).collect();

            let item = |id: SharedString| {
                div()
                    .id(id)
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1p5()
                    .rounded(radius::sm())
                    .text_sm()
                    .cursor_pointer()
                    .hover(|s| s.bg(color::secondary()))
            };

            div()
                .flex()
                .flex_col()
                .w_full()
                // CommandInput
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .border_b_1()
                        .border_color(color::border())
                        .child(icon(Lucide::Search).text_color(color::muted_foreground()))
                        .child(Input::new(&search).appearance(false).h_9().text_sm()),
                )
                // CommandList
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .p_1()
                        .when(options.is_empty(), |el| {
                            el.child(div().py_6().text_center().text_sm().child("No results found."))
                        })
                        .children(options.into_iter().map(|option| {
                            let is_selected = selected.iter().any(|s| s == option.value);
                            let value = option.value;
                            let table = table.clone();
                            item(option.value.into())
                                .on_click(move |_, _, cx| {
                                    table.update(cx, |t, cx| t.toggle_status(value, cx));
                                })
                                .child(
                                    div()
                                        .mr_2()
                                        .flex()
                                        .flex_shrink_0()
                                        .items_center()
                                        .justify_center()
                                        .size_4()
                                        .rounded(radius::sm())
                                        .border_1()
                                        .border_color(color::primary())
                                        .when(is_selected, |el| {
                                            el.bg(color::primary())
                                                .text_color(color::primary_foreground())
                                                .child(icon(Lucide::Check))
                                        })
                                        .when(!is_selected, |el| el.opacity(0.5)),
                                )
                                .child(
                                    div()
                                        .mr_2()
                                        .child(icon(option.icon).text_color(color::muted_foreground())),
                                )
                                .child(option.label)
                        }))
                        .when(!selected.is_empty(), |el| {
                            let table = table.clone();
                            el.child(div().h_px().w_full().my_1().bg(color::border())).child(
                                item("clear-filters".into())
                                    .justify_center()
                                    .on_click(move |_, _, cx| {
                                        table.update(cx, |t, cx| t.set_status_filter(Vec::new(), cx));
                                    })
                                    .child("Clear filters"),
                            )
                        }),
                )
        })
}
