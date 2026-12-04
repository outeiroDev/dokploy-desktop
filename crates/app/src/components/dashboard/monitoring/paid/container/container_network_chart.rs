//! ≈ `paid/container/container-network-chart.tsx`

use dokploy_api::schema::monitoring::ContainerMetric;
use gpui_kit::*;

use super::container_chart::{Series, container_chart};
use crate::globals::color;

pub fn container_network_chart(data: &[ContainerMetric]) -> Div {
    let (input, output, in_unit, out_unit) = data.last().map_or((0., 0., "B".to_string(), "B".to_string()), |m| {
        (m.network.input, m.network.output, m.network.input_unit.clone(), m.network.output_unit.clone())
    });
    let units: Vec<(String, String)> = data
        .iter()
        .map(|m| (m.network.input_unit.clone(), m.network.output_unit.clone()))
        .collect();
    container_chart(
        "container-network-chart",
        "Network I/O",
        format!("Input: {input}{in_unit} / Output: {output}{out_unit}"),
        data.iter().map(|m| m.timestamp.clone()).collect(),
        vec![
            Series {
                label: "Input",
                color: color::chart_3(),
                top_opacity: 0.8,
                values: data.iter().map(|m| m.network.input).collect(),
            },
            Series {
                label: "Output",
                color: color::chart_4(),
                top_opacity: 0.8,
                values: data.iter().map(|m| m.network.output).collect(),
            },
        ],
        false,
        move |series, ix, v| {
            let unit = units.get(ix).map(|(i, o)| if series == 0 { i.clone() } else { o.clone() });
            format!("{v}{}", unit.unwrap_or_default())
        },
    )
}
