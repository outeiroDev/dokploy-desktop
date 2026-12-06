//! ≈ `components/dashboard/monitoring/paid/servers/memory-chart.tsx`
//!
//! Dokploy pinta dous `YAxis` (porcentaxe á esquerda e GB á dereita); `AreaChart` de
//! gpui-kit só ten un, así que queda o da esquerda e os GB van no tooltip e na descrición.

use dokploy_api::schema::monitoring::ServerMetric;
use gpui_kit::*;

use crate::components::dashboard::monitoring::paid::container::container_chart::{Series, YAxis, area_card};
use crate::globals::color;

pub fn memory_chart(data: &[ServerMetric]) -> Div {
    let latest = data.last().cloned().unwrap_or_default();
    let used_gb: Vec<f64> = data.iter().map(|m| m.mem_used_gb).collect();
    area_card(
        "server-memory-chart",
        "Memory",
        format!(
            "Memory Usage: {} GB of {} GB ({}%)",
            latest.mem_used_gb, latest.mem_total, latest.mem_used
        ),
        data.iter().map(|m| m.timestamp.clone()).collect(),
        vec![Series {
            label: "Memory",
            color: color::chart_2(),
            top_opacity: 0.8,
            values: data.iter().map(|m| m.mem_used).collect(),
        }],
        Some(YAxis::percent()),
        // Sen `ChartLegend` en Dokploy.
        false,
        move |_, ix, v| format!("{v}% ({} GB)", used_gb.get(ix).copied().unwrap_or_default()),
    )
}
