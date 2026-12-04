//! ≈ `free/container/docker-cpu-chart.tsx`

use dokploy_api::monitoring::units::parse_float;
use dokploy_api::schema::monitoring::StatsEntry;
use gpui_kit::*;

use super::show_free_container_monitoring::js_string;
use crate::components::ui::chart::{AreaSeries, area_chart, nice};
use crate::globals::color;

pub fn docker_cpu_chart(data: &[StatsEntry]) -> impl IntoElement {
    // `usage: item.value.toString().split("%")[0]`
    let usage = data
        .iter()
        .map(|e| parse_float(js_string(&e.value).split('%').next().unwrap_or("")).unwrap_or(0.))
        .collect();
    area_chart(
        "docker-cpu-chart",
        data.iter().map(|e| e.time.clone()).collect(),
        vec![AreaSeries {
            label: "CPU Usage",
            color: color::chart_1(),
            values: usage,
        }],
        Some((0., 100.)),
        |v| format!("{}%", nice(v)),
        |_, v| format!("{}%", nice(v)),
    )
}
