//! ≈ `components/dashboard/requests/columns.tsx`: columnas da táboa de peticións.

use chrono::Local;
use dokploy_api::schema::access_log::LogEntry;
use gpui_kit::*;

use crate::components::ui::badge::{self, Variant};
use crate::globals::{color, radius};

/// Columnas (`accessorKey`) na orde de Dokploy. `id()` é o que se mostra en "Columns".
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Column {
    Level,
    RequestPath,
    Time,
}

impl Column {
    pub const ALL: [Self; 3] = [Self::Level, Self::RequestPath, Self::Time];

    pub fn id(self) -> &'static str {
        match self {
            Self::Level => "level",
            Self::RequestPath => "RequestPath",
            Self::Time => "time",
        }
    }

    /// `className="capitalize"` sobre o id.
    pub fn menu_label(self) -> String {
        let id = self.id();
        id[..1].to_uppercase() + &id[1..]
    }

    /// Texto do botón da cabeceira e se ordena (`column.toggleSorting`).
    pub fn header(self) -> (&'static str, bool) {
        match self {
            Self::Level => ("Level", false),
            Self::RequestPath => ("Message", true),
            Self::Time => ("Time", true),
        }
    }

    /// Ancho da columna: GPUI non ten `table-layout: auto`, así que Level e Time
    /// levan ancho fixo e Message colle o resto.
    pub fn apply_width(self, el: Div) -> Div {
        match self {
            Self::Level => el.w(px(112.)).flex_shrink_0(),
            Self::RequestPath => el.flex_1().min_w_0(),
            Self::Time => el.w(px(220.)).flex_shrink_0(),
        }
    }
}

/// `getStatusColor`
pub fn status_variant(status: i64) -> Variant {
    match status {
        0 => Variant::Secondary,
        100..=199 | 300..=399 => Variant::Outline,
        200..=299 => Variant::Default,
        _ => Variant::Destructive,
    }
}

/// `formatStatusLabel`
fn status_label(status: i64) -> String {
    if status == 0 { "N/A".into() } else { status.to_string() }
}

/// `formatDuration` (nanosegundos → µs / ms / s).
pub fn format_duration(nanos: f64) -> String {
    let ms = nanos / 1_000_000.;
    if ms < 1. {
        format!("{:.2} µs", nanos / 1000.)
    } else if ms < 1000. {
        format!("{ms:.2} ms")
    } else {
        format!("{:.2} s", ms / 1000.)
    }
}

/// `OriginStatus || DownstreamStatus`
fn effective_status(log: &LogEntry) -> i64 {
    match log.num("OriginStatus") as i64 {
        0 => log.num("DownstreamStatus") as i64,
        s => s,
    }
}

/// `cell` de cada columna.
pub fn cell(column: Column, log: &LogEntry) -> AnyElement {
    match column {
        Column::Level => div().child(log.str("level").to_string()).into_any_element(),
        Column::RequestPath => {
            let status = effective_status(log);
            div()
                .flex()
                .flex_col()
                .gap_2()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_3()
                        .child(log.str("RequestMethod").to_string())
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .px_1p5()
                                .py_1()
                                .rounded(radius::lg())
                                .bg(color::muted())
                                .child(log.str("RequestAddr").to_string()),
                        )
                        // `break-all`
                        .child(div().min_w_0().whitespace_normal().child(log.str("RequestPath").to_string())),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_3()
                        .w_full()
                        .child(badge::badge(status_variant(status), format!("Status: {}", status_label(status))))
                        .child(badge::badge(
                            Variant::Secondary,
                            format!("Exec Time: {}", format_duration(log.num("Duration"))),
                        ))
                        .child(badge::badge(Variant::Secondary, format!("IP: {}", log.str("ClientAddr")))),
                )
                .into_any_element()
        }
        // `format(new Date(log.StartUTC), "yyyy-MM-dd HH:mm:ss")` (hora local)
        Column::Time => div()
            .child(
                log.start_utc()
                    .map(|t| t.with_timezone(&Local).format("%Y-%m-%d %H:%M:%S").to_string())
                    .unwrap_or_default(),
            )
            .into_any_element(),
    }
}

#[cfg(test)]
mod tests {
    // Sen `use super::*`: traería a macro `test` de GPUI.
    use super::{Column, Variant, format_duration, status_variant};

    #[test]
    fn durations_like_dokploy() {
        assert_eq!(format_duration(500.), "0.50 µs");
        assert_eq!(format_duration(1_500_000.), "1.50 ms");
        assert_eq!(format_duration(2_500_000_000.), "2.50 s");
    }

    #[test]
    fn status_colors() {
        assert!(status_variant(0) == Variant::Secondary);
        assert!(status_variant(204) == Variant::Default);
        assert!(status_variant(301) == Variant::Outline);
        assert!(status_variant(404) == Variant::Destructive);
        assert!(status_variant(503) == Variant::Destructive);
    }

    #[test]
    fn menu_labels_capitalized() {
        assert_eq!(Column::Level.menu_label(), "Level");
        assert_eq!(Column::RequestPath.menu_label(), "RequestPath");
        assert_eq!(Column::Time.menu_label(), "Time");
    }
}
