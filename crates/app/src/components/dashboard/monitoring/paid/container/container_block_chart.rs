//! ≈ `paid/container/container-block-chart.tsx`

use dokploy_api::schema::monitoring::ContainerMetric;
use gpui_kit::*;

use super::container_chart::{Series, container_chart};

pub fn container_block_chart(data: &[ContainerMetric]) -> Div {
    let (read, write, read_unit, write_unit) = data.last().map_or((0., 0., "B".to_string(), "B".to_string()), |m| {
        (m.block_io.read, m.block_io.write, m.block_io.read_unit.clone(), m.block_io.write_unit.clone())
    });
    let units: Vec<(String, String)> = data
        .iter()
        .map(|m| (m.block_io.read_unit.clone(), m.block_io.write_unit.clone()))
        .collect();
    container_chart(
        "container-block-chart",
        "Block I/O",
        format!("Read: {read}{read_unit} / Write: {write}{write_unit}"),
        data.iter().map(|m| m.timestamp.clone()).collect(),
        vec![
            // `hsl(217, 91%, 60%)` e `hsl(142, 71%, 45%)`
            Series {
                label: "Read",
                color: hsla(217. / 360., 0.91, 0.60, 1.),
                top_opacity: 0.3,
                values: data.iter().map(|m| m.block_io.read).collect(),
            },
            Series {
                label: "Write",
                color: hsla(142. / 360., 0.71, 0.45, 1.),
                top_opacity: 0.3,
                values: data.iter().map(|m| m.block_io.write).collect(),
            },
        ],
        false,
        move |series, ix, v| {
            let unit = units.get(ix).map(|(r, w)| if series == 0 { r.clone() } else { w.clone() });
            format!("{v}{}", unit.unwrap_or_default())
        },
    )
}
