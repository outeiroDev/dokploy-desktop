//! ≈ `paid/container/container-cpu-chart.tsx`

use dokploy_api::schema::monitoring::ContainerMetric;
use gpui_kit::*;

use super::container_chart::{Series, container_chart};
use crate::globals::color;

pub fn container_cpu_chart(data: &[ContainerMetric]) -> Div {
    let latest = data.last().map_or(0., |m| m.cpu);
    container_chart(
        "container-cpu-chart",
        "CPU",
        format!("CPU Usage: {latest}%"),
        data.iter().map(|m| m.timestamp.clone()).collect(),
        vec![Series {
            label: "CPU",
            color: color::chart_1(),
            top_opacity: 0.8,
            values: data.iter().map(|m| m.cpu).collect(),
        }],
        true,
        |_, _, v| format!("{v}%"),
    )
}
