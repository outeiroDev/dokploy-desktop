//! ≈ `free/container/docker-memory-chart.tsx`

use dokploy_api::schema::monitoring::StatsEntry;
use gpui_kit::*;

use super::show_free_container_monitoring::{convert_memory_to_bytes, round2};
use crate::components::ui::chart::{AreaSeries, area_chart, nice};
use crate::globals::color;

pub fn docker_memory_chart(data: &[StatsEntry], memory_limit_gb: f64) -> impl IntoElement {
    // `usage: (convertMemoryToBytes(item.value.used) / 1024 ** 3).toFixed(2)`
    let usage = data
        .iter()
        .map(|e| round2(convert_memory_to_bytes(e.value.get("used")) / 1024f64.powi(3)))
        .collect();
    area_chart(
        "docker-memory-chart",
        data.iter().map(|e| e.time.clone()).collect(),
        vec![AreaSeries {
            label: "Memory (GB)",
            color: color::chart_2(),
            values: usage,
        }],
        Some((0., round2(memory_limit_gb))),
        |v| format!("{} GB", nice(v)),
        |_, v| format!("{} GB", nice(v)),
    )
}
