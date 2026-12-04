//! ≈ `free/container/docker-block-chart.tsx`

use dokploy_api::monitoring::units::{format_mb, to_mb};
use dokploy_api::schema::monitoring::StatsEntry;
use gpui_kit::*;
use serde_json::Value;

use crate::components::ui::chart::{AreaSeries, area_chart, nice};
use crate::globals::color;

pub fn docker_block_chart(data: &[StatsEntry]) -> impl IntoElement {
    let field = |key: &str| data.iter().map(|e| to_mb(e.value.get(key).unwrap_or(&Value::Null))).collect();
    area_chart(
        "docker-block-chart",
        data.iter().map(|e| e.time.clone()).collect(),
        vec![
            AreaSeries {
                label: "Read (MB)",
                color: color::chart_1(),
                values: field("readMb"),
            },
            AreaSeries {
                label: "Write (MB)",
                color: color::chart_2(),
                values: field("writeMb"),
            },
        ],
        None,
        nice,
        |_, v| format_mb(&Value::from(v)),
    )
}
