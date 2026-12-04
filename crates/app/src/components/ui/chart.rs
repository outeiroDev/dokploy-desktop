//! ≈ `components/ui/chart.tsx` (recharts) sobre os charts de `gpui-kit`.
//!
//! - `area_chart`: o `AreaChart` que usan as gráficas de monitorización
//!   (`CartesianGrid vertical={false}`, `YAxis` sen liñas, recheo en degradado
//!   0.8 → 0.1, trazo de 2px e sen eixe X).
//! - `legend`: `ChartLegendContent` (cadrado de 8px + etiqueta, centrado).
//! - `format_ppp_pp`: o `format(date, "PPpp")` de date-fns dos tooltips.

use chrono::{DateTime, Local};
use gpui_kit::component::chart::AreaChart;
use gpui_kit::*;

use crate::globals::color;

/// Unha serie: etiqueta da lenda/tooltip, cor (`--color-<key>`) e un valor por punto.
pub struct AreaSeries {
    pub label: &'static str,
    pub color: Hsla,
    pub values: Vec<f64>,
}

/// Un punto do eixe X (`name: "Point N"`, `time`).
#[derive(Clone)]
struct Point {
    index: usize,
    time: Option<String>,
    values: Vec<f64>,
}

/// `<ChartContainer className="mt-4 h-40 w-full"><AreaChart>` + lenda.
///
/// `tooltip_value(serie, valor)` dá o texto de cada fila do tooltip.
pub fn area_chart(
    id: impl Into<ElementId>,
    times: Vec<Option<String>>,
    series: Vec<AreaSeries>,
    y_domain: Option<(f64, f64)>,
    y_tick_format: impl Fn(f64) -> String + 'static,
    tooltip_value: impl Fn(usize, f64) -> String + 'static,
) -> impl IntoElement {
    let points: Vec<Point> = times
        .into_iter()
        .enumerate()
        .map(|(index, time)| Point {
            index,
            time,
            values: series.iter().map(|s| s.values.get(index).copied().unwrap_or(0.)).collect(),
        })
        .collect();

    let mut chart = AreaChart::new(points)
        .id(id)
        .x(|p: &Point| SharedString::from(format!("Point {}", p.index + 1)))
        .x_axis(false)
        .y_axis(true)
        .y_tick_format(y_tick_format)
        .grid(true)
        .grid_dashed(false)
        .natural()
        .tooltip_title(|p: &Point| p.time.as_deref().map(format_ppp_pp).unwrap_or_default().into())
        .tooltip_value(move |_, i, v| tooltip_value(i, v).into());
    for (i, s) in series.iter().enumerate() {
        chart = chart
            .y(move |p: &Point| p.values[i])
            .stroke(s.color)
            .fill(linear_gradient(
                180.,
                linear_color_stop(s.color.opacity(0.8), 0.05),
                linear_color_stop(s.color.opacity(0.1), 0.95),
            ))
            .name(s.label);
    }
    if let Some((min, max)) = y_domain.filter(|(min, max)| max > min) {
        chart = chart.y_domain(min, max);
    }

    let legend_items: Vec<(&'static str, Hsla)> = series.iter().map(|s| (s.label, s.color)).collect();
    div()
        .mt_4()
        .w_full()
        .flex()
        .flex_col()
        .text_xs()
        .text_color(color::muted_foreground())
        .child(div().h_40().w_full().pt(px(10.)).pr(px(10.)).child(chart))
        .child(legend(&legend_items))
}

/// `ChartLegendContent`: `flex items-center justify-center gap-4 pt-3`.
pub fn legend(items: &[(&'static str, Hsla)]) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .gap_4()
        .pt_3()
        .text_xs()
        .text_color(color::foreground())
        .children(items.iter().map(|(label, c)| {
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .child(div().flex_shrink_0().size_2().rounded(px(2.)).bg(*c))
                .child(*label)
        }))
}

/// Número para ticks e tooltips: ata 2 decimais, sen ceros sobrantes (`25`, `1.5`).
pub fn nice(v: f64) -> String {
    let s = format!("{:.2}", (v * 100.).round() / 100.);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// date-fns `format(date, "PPpp")` en en-US e hora local: `Dec 4, 2026, 4:38:00 PM`.
pub fn format_ppp_pp(iso: &str) -> String {
    DateTime::parse_from_rfc3339(iso)
        .map(|d| d.with_timezone(&Local).format("%b %-d, %Y, %-I:%M:%S %p").to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use chrono::{Local, TimeZone};

    use super::format_ppp_pp;

    #[test]
    fn ppp_pp_like_date_fns() {
        let local = Local.with_ymd_and_hms(2026, 12, 4, 16, 38, 0).unwrap();
        assert_eq!(format_ppp_pp(&local.to_rfc3339()), "Dec 4, 2026, 4:38:00 PM");
        assert_eq!(format_ppp_pp("non"), "");
        assert_eq!(super::nice(25.), "25");
        assert_eq!(super::nice(1.904), "1.9");
    }
}
