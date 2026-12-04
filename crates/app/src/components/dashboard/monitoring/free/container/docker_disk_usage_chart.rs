//! ≈ `free/container/docker-disk-usage-chart.tsx`: donut de `docker system df`
//! (`settings.getDockerDiskUsage`) co total no centro e botón de refrescar.

use dokploy_api::routers::settings;
use dokploy_api::schema::monitoring::DockerDiskUsage;
use gpui_kit::component::chart::PieChart;
use gpui_kit::*;

use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::chart::legend;
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::color;
use crate::utils::api;

/// `TYPE_TO_KEY` + `chartConfig`: clave, etiqueta e cor de cada tipo.
fn config(kind: &str) -> (&'static str, Hsla) {
    match kind {
        "Images" => ("Images", color::chart_1()),
        "Containers" => ("Containers", color::chart_2()),
        "Local Volumes" => ("Volumes", color::chart_3()),
        "Build Cache" => ("Build Cache", color::chart_4()),
        _ => ("", color::muted_foreground()),
    }
}

/// `formatSize(bytes)`
pub fn format_size(bytes: f64) -> String {
    let k = 1024f64;
    if bytes >= k.powi(3) {
        format!("{:.2} GB", bytes / k.powi(3))
    } else if bytes >= k.powi(2) {
        format!("{:.1} MB", bytes / k.powi(2))
    } else if bytes >= k {
        format!("{:.1} KB", bytes / k)
    } else {
        format!("{bytes} B")
    }
}

#[derive(Clone)]
struct Slice {
    label: SharedString,
    color: Hsla,
    /// Valor debuxado: o real, pero cun mínimo de 15° (`minAngle={15}`).
    shown: f32,
    tooltip: SharedString,
}

pub struct DockerDiskUsageChart {
    data: Option<Vec<DockerDiskUsage>>,
    refetching: bool,
    _load: Option<Task<()>>,
}

impl DockerDiskUsageChart {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            data: None,
            refetching: false,
            _load: None,
        };
        this.fetch(cx);
        this
    }

    fn fetch(&mut self, cx: &mut Context<Self>) {
        self.refetching = self.data.is_some();
        cx.notify();
        let request = api::call(cx, |c| async move { settings::get_docker_disk_usage(&c).await });
        self._load = Some(cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(data) => this.data = Some(data),
                    Err(err) => {
                        eprintln!("dokploy-desk: {err:#}");
                        this.data.get_or_insert_with(Vec::new);
                    }
                }
                this.refetching = false;
                cx.notify();
            })
            .ok();
        }));
    }
}

impl Render for DockerDiskUsageChart {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(data) = &self.data else {
            return div()
                .flex()
                .items_center()
                .justify_center()
                .h_64()
                .child(icon(Lucide::LoaderCircle).size_5().text_color(color::muted_foreground()))
                .into_any_element();
        };

        let items: Vec<&DockerDiskUsage> = data.iter().filter(|d| d.size_bytes > 0.).collect();
        if items.is_empty() {
            return div()
                .mt_4()
                .text_xs()
                .text_color(color::muted_foreground())
                .child("No Docker disk usage data available.")
                .into_any_element();
        }

        let total: f64 = items.iter().map(|d| d.size_bytes).sum();
        let min_value = total * 15. / 360.;
        let slices: Vec<Slice> = items
            .iter()
            .map(|d| {
                let (label, color) = config(&d.kind);
                let label: SharedString = if label.is_empty() { d.kind.clone().into() } else { label.into() };
                Slice {
                    label,
                    color,
                    shown: d.size_bytes.max(min_value) as f32,
                    tooltip: format!(
                        "{} — {} active / {} total — Reclaimable: {}",
                        d.size, d.active, d.total_count, d.reclaimable
                    )
                    .into(),
                }
            })
            .collect();
        let legend_items: Vec<(&'static str, Hsla)> = items
            .iter()
            .map(|d| config(&d.kind))
            .filter(|(label, _)| !label.is_empty())
            .collect();

        let pie = PieChart::new(slices)
            .id("docker-disk-usage")
            .value(|s: &Slice| s.shown)
            .color(|s: &Slice| s.color)
            .inner_radius(60.)
            .outer_radius(85.)
            // `strokeWidth={3} stroke="hsl(var(--background))"`: oco entre porcións.
            .pad_angle(0.035)
            .tooltip_name(|s: &Slice| s.label.clone())
            .tooltip_value(|s: &Slice, _, _| s.tooltip.clone());

        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .text_color(color::muted_foreground())
                            .child(format!("Total: {}", format_size(total))),
                    )
                    .child(
                        Button::new("refresh-disk-usage")
                            .variant(Variant::Ghost)
                            .size(Size::IconXs)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.refetching {
                                    this.fetch(cx)
                                }
                            }))
                            .child(icon(if self.refetching { Lucide::LoaderCircle } else { Lucide::RefreshCw }).size_3p5()),
                    ),
            )
            // `ChartContainer className="mx-auto w-full max-h-[250px]"`
            .child(
                div()
                    .flex()
                    .flex_col()
                    .h(px(250.))
                    .w_full()
                    .text_xs()
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .child(pie)
                            .child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        div()
                                            .text_2xl()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(color::foreground())
                                            .child(format_size(total)),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(color::muted_foreground())
                                            .child("Docker Usage"),
                                    ),
                            ),
                    )
                    .child(legend(&legend_items)),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::format_size;

    #[test]
    fn like_format_size() {
        assert_eq!(format_size(38_740_605_009.92), "36.08 GB");
        assert_eq!(format_size(177_523_916.8), "169.3 MB");
        assert_eq!(format_size(2048.), "2.0 KB");
        assert_eq!(format_size(12.), "12 B");
    }
}
