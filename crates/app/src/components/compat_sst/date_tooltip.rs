//! ≈ `components/shared/date-tooltip.tsx`: data relativa co formato completo no tooltip.

use chrono::{DateTime, Local, Utc};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;

use crate::globals::color;
use crate::utils::date::format_distance_to_now;

/// `format(date, "PPpp")` (date-fns, en-US): `Dec 4, 2026, 4:38:00 PM`.
pub fn format_full(date: DateTime<Utc>) -> String {
    date.with_timezone(&Local).format("%b %-d, %Y, %-I:%M:%S %p").to_string()
}

pub fn date_tooltip(id: impl Into<ElementId>, date: DateTime<Utc>) -> Stateful<Div> {
    let full: SharedString = format_full(date).into();
    div()
        .id(id.into())
        .flex()
        .items_center()
        .text_color(color::muted_foreground())
        .child(format_distance_to_now(date))
        .tooltip(move |window, cx| Tooltip::new(full.clone()).build(window, cx))
}
