//! ≈ `components/dashboard/monitoring/paid/servers/cpu-chart.tsx`

use dokploy_api::schema::monitoring::ServerMetric;
use gpui_kit::*;

use crate::components::dashboard::monitoring::paid::container::container_chart::{Series, YAxis, area_card};
use crate::globals::color;

pub fn cpu_chart(data: &[ServerMetric]) -> Div {
    let latest = data.last().map_or(0., |m| m.cpu);
    area_card(
        "server-cpu-chart",
        "CPU",
        format!("CPU Usage: {latest}%"),
        data.iter().map(|m| m.timestamp.clone()).collect(),
        vec![Series {
            label: "CPU",
            color: color::chart_1(),
            top_opacity: 0.8,
            values: data.iter().map(|m| m.cpu).collect(),
        }],
        Some(YAxis::percent()),
        true,
        |_, _, v| format!("{v}%"),
    )
}
