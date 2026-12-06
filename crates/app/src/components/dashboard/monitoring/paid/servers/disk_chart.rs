//! ≈ `components/dashboard/monitoring/paid/servers/disk-chart.tsx`
//!
//! O `RadialBarChart` de recharts debúxase cun `PieChart` de dúas porcións: a usada en
//! `chart-2` e o resto co fondo `muted` (o `background` do `RadialBar`).

use dokploy_api::schema::monitoring::ServerMetric;
use gpui_kit::component::chart::PieChart;
use gpui_kit::*;

use crate::components::ui::card::{card, card_title, description};
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::color;

#[derive(Clone)]
struct Slice {
    value: f32,
    color: Hsla,
}

/// `(totalDiskGB * diskUsed) / 100`
pub fn used_disk_gb(metrics: &ServerMetric) -> f64 {
    metrics.total_disk * metrics.disk_used / 100.
}

pub fn disk_chart(metrics: &ServerMetric) -> Div {
    let disk_used = metrics.disk_used.clamp(0., 100.);
    let slices = vec![
        Slice { value: disk_used as f32, color: color::chart_2() },
        Slice { value: (100. - disk_used) as f32, color: color::muted() },
    ];
    let pie = PieChart::new(slices)
        .id("server-disk-chart")
        .interactive(false)
        .value(|s: &Slice| s.value)
        .color(|s: &Slice| s.color)
        .inner_radius(80.)
        .outer_radius(110.);

    card()
        .flex()
        .flex_col()
        .bg(transparent_black())
        // `CardHeader className="items-center border-b pb-5"`
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_1p5()
                .p_6()
                .pb_5()
                .border_b_1()
                .border_color(color::border())
                .child(card_title("Disk"))
                .child(description("Storage Space")),
        )
        // `CardContent className="flex-1 pb-0"` co `ChartContainer` cadrado de 250px.
        .child(
            div().flex_1().px_6().flex().justify_center().child(
                div()
                    .relative()
                    .size(px(250.))
                    .child(div().absolute().inset_0().child(pie))
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .child(div().text_size(rems(2.25)).font_weight(FontWeight::BOLD).child(format!("{:.1}%", metrics.disk_used)))
                            .child(div().text_sm().text_color(color::muted_foreground()).child("Used")),
                    ),
            ),
        )
        // `CardFooter className="flex-col gap-2 text-sm"`
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .p_6()
                .pt_0()
                .text_sm()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .font_weight(FontWeight::MEDIUM)
                        .child(icon(Lucide::HardDrive))
                        .child(format!("{:.1} GB used", used_disk_gb(metrics))),
                )
                .child(
                    div()
                        .text_color(color::muted_foreground())
                        .child(format!("Of {:.1} GB total", metrics.total_disk)),
                ),
        )
}

#[cfg(test)]
mod tests {
    use dokploy_api::schema::monitoring::ServerMetric;

    use super::used_disk_gb;

    #[test]
    fn used_gb_from_percentage() {
        let m = ServerMetric { disk_used: 25., total_disk: 200., ..Default::default() };
        assert_eq!(used_disk_gb(&m), 50.);
    }
}
