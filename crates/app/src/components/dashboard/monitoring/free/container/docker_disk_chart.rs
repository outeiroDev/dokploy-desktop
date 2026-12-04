//! ≈ `free/container/docker-disk-chart.tsx`

use dokploy_api::schema::monitoring::StatsEntry;
use gpui_kit::*;

use super::show_free_container_monitoring::number;
use crate::components::ui::chart::{AreaSeries, area_chart, nice};
use crate::globals::color;

pub fn docker_disk_chart(data: &[StatsEntry], disk_total: f64) -> impl IntoElement {
    let used = data.iter().map(|e| number(e.value.get("diskUsage"))).collect();
    area_chart(
        "docker-disk-chart",
        data.iter().map(|e| e.time.clone()).collect(),
        vec![AreaSeries {
            label: "Used (GB)",
            color: color::chart_3(),
            values: used,
        }],
        Some((0., disk_total)),
        |v| format!("{} GB", nice(v)),
        |_, v| format!("{} GB", nice(v)),
    )
}
