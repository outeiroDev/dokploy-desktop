//! A tarxeta común das gráficas de pago (`<Card className="bg-transparent">` con
//! `CardHeader className="border-b py-5"` e un `AreaChart` de 250px con eixe X de datas).
//! `components/ui/chart.rs` é a variante gratuíta (sen eixe X e de 160px).

use chrono::{DateTime, Local};
use gpui_kit::component::chart::AreaChart;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::card::{card, card_title, description};
use crate::components::ui::chart::legend;
use crate::globals::color;

/// `formatTimestamp`: `new Date(iso).toLocaleString()` en en-US.
pub fn format_timestamp(timestamp: &str) -> String {
    if !timestamp.contains('T') {
        return "Fecha inválida".into();
    }
    DateTime::parse_from_rfc3339(timestamp)
        .map(|d| d.with_timezone(&Local).format("%-m/%-d/%Y, %-I:%M:%S %p").to_string())
        .unwrap_or_else(|_| "Fecha inválida".into())
}

/// Unha `<Area>`: etiqueta, cor, opacidade do degradado (0.8 ou 0.3 → 0.1) e valores.
pub struct Series {
    pub label: &'static str,
    pub color: Hsla,
    pub top_opacity: f32,
    pub values: Vec<f64>,
}

#[derive(Clone)]
struct Point {
    index: usize,
    timestamp: String,
    values: Vec<f64>,
}

/// Tarxeta con título, descrición e a gráfica. `tooltip_value(serie, punto, valor)`.
pub fn container_chart(
    id: &'static str,
    title: &'static str,
    subtitle: String,
    timestamps: Vec<String>,
    series: Vec<Series>,
    percent: bool,
    tooltip_value: impl Fn(usize, usize, f64) -> String + 'static,
) -> Div {
    area_card(id, title, subtitle, timestamps, series, percent.then(YAxis::percent), true, tooltip_value)
}

/// O `<YAxis>`: dominio fixo e formato das marcas.
pub struct YAxis {
    pub domain: Option<(f64, f64)>,
    pub format: Box<dyn Fn(f64) -> String>,
}

impl YAxis {
    /// `domain={[0, 100]}` e `tickFormatter={(v) => `${v}%`}`.
    pub fn percent() -> Self {
        Self { domain: Some((0., 100.)), format: Box::new(|v| format!("{v}%")) }
    }
}

/// Coma `container_chart`, co `YAxis` que se lle pase e o `ChartLegend` opcional
/// (as gráficas de `paid/servers`).
#[allow(clippy::too_many_arguments)]
pub fn area_card(
    id: &'static str,
    title: &'static str,
    subtitle: String,
    timestamps: Vec<String>,
    series: Vec<Series>,
    y_axis: Option<YAxis>,
    show_legend: bool,
    tooltip_value: impl Fn(usize, usize, f64) -> String + 'static,
) -> Div {
    let points: Vec<Point> = timestamps
        .into_iter()
        .enumerate()
        .map(|(i, timestamp)| Point {
            index: i,
            timestamp,
            values: series.iter().map(|s| s.values.get(i).copied().unwrap_or(0.)).collect(),
        })
        .collect();
    let mut chart = AreaChart::new(points)
        .id(id)
        .x(|p: &Point| SharedString::from(format_timestamp(&p.timestamp)))
        .x_axis(true)
        .x_tick_count(4)
        .y_axis(true)
        .grid(true)
        .grid_dashed(false)
        .natural()
        .tooltip_title(|p: &Point| format_timestamp(&p.timestamp).into());
    if let Some(y) = y_axis {
        if let Some((min, max)) = y.domain {
            chart = chart.y_domain(min, max);
        }
        chart = chart.y_tick_format(y.format);
    }
    chart = chart.tooltip_value(move |p: &Point, i, v| tooltip_value(i, p.index, v).into());
    for (i, s) in series.iter().enumerate() {
        chart = chart
            .y(move |p: &Point| p.values[i])
            .stroke(s.color)
            .fill(linear_gradient(
                180.,
                linear_color_stop(s.color.opacity(s.top_opacity), 0.05),
                linear_color_stop(s.color.opacity(0.1), 0.95),
            ))
            .name(s.label);
    }
    let items: Vec<(&'static str, Hsla)> = series.iter().map(|s| (s.label, s.color)).collect();

    card()
        .bg(transparent_black())
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .px_6()
                .py_5()
                .border_b_1()
                .border_color(color::border())
                .child(card_title(title))
                .child(description(subtitle)),
        )
        .child(
            div()
                .px_6()
                .pt_6()
                .pb_6()
                .text_xs()
                .text_color(color::muted_foreground())
                .child(div().h(px(250.)).w_full().child(chart))
                .when(show_legend, |el| el.child(legend(&items))),
        )
}

#[cfg(test)]
mod tests {
    use super::format_timestamp;

    #[test]
    fn invalid_timestamps() {
        assert_eq!(format_timestamp(""), "Fecha inválida");
        assert_eq!(format_timestamp("nope T"), "Fecha inválida");
        assert!(format_timestamp("2026-12-04T10:00:00Z").contains("2026"));
    }
}
