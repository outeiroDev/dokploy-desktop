//! ≈ `components/shared/date-tooltip.tsx`: "Created about 2 hours ago" e a data completa
//! (`format(date, "PPpp")`) no tooltip.

use chrono::{DateTime, Utc};
use dokploy_api::schema::overview::parse_date;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;

use crate::globals::color;
use crate::utils::date::{format_distance_to_now, format_pppp};


pub fn date_tooltip(id: impl Into<ElementId>, prefix: &str, date: DateTime<Utc>) -> Stateful<Div> {
    let full = format_pppp(date);
    div()
        .id(id.into())
        .flex()
        .items_center()
        .text_color(color::muted_foreground())
        .child(if prefix.is_empty() {
            format_distance_to_now(date)
        } else {
            format!("{prefix} {}", format_distance_to_now(date))
        })
        .tooltip(move |window, cx| Tooltip::new(full.clone()).build(window, cx))
}

/// A mesma tarxeta cando a data chega como texto (táboas de Overview); `—` se non se pode ler.
pub fn date_tooltip_str(id: impl Into<ElementId>, date: &str) -> AnyElement {
    match parse_date(date) {
        Some(date) => date_tooltip(id, "", date).into_any_element(),
        None => div().text_color(color::muted_foreground()).child("—").into_any_element(),
    }
}
