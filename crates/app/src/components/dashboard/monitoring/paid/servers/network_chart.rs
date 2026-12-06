//! ≈ `components/dashboard/monitoring/paid/servers/network-chart.tsx`

use dokploy_api::schema::monitoring::ServerMetric;
use gpui_kit::*;

use crate::components::dashboard::monitoring::paid::container::container_chart::{Series, YAxis, area_card};
use crate::globals::color;

/// `formatNetworkGB`: MB → GB cun decimal.
pub fn format_network_gb(value_in_mb: f64) -> String {
    if value_in_mb.is_nan() {
        return "0".into();
    }
    format!("{:.1}", value_in_mb / 1024.)
}

pub fn network_chart(data: &[ServerMetric]) -> Div {
    let latest = data.last().cloned().unwrap_or_default();
    let totals: Vec<(f64, f64)> = data.iter().map(|m| (m.network_out, m.network_in)).collect();
    area_card(
        "server-network-chart",
        "Network",
        format!(
            "Network Total: ↑ {} GB ↓ {} GB (since Boot)",
            format_network_gb(latest.network_out),
            format_network_gb(latest.network_in)
        ),
        data.iter().map(|m| m.timestamp.clone()).collect(),
        vec![
            Series {
                label: "Network In",
                color: color::chart_3(),
                top_opacity: 0.8,
                values: data.iter().map(|m| m.network_in).collect(),
            },
            Series {
                label: "Network Out",
                color: color::chart_4(),
                top_opacity: 0.8,
                values: data.iter().map(|m| m.network_out).collect(),
            },
        ],
        Some(YAxis { domain: None, format: Box::new(|v| format!("{} GB", format_network_gb(v))) }),
        true,
        // O tooltip de Dokploy amosa os dous totais xuntos.
        move |_, ix, _| {
            let (out, input) = totals.get(ix).copied().unwrap_or_default();
            format!("↑ {} GB ↓ {} GB", format_network_gb(out), format_network_gb(input))
        },
    )
}

#[cfg(test)]
mod tests {
    use super::format_network_gb;

    #[test]
    fn mb_to_gb() {
        assert_eq!(format_network_gb(2048.), "2.0");
        assert_eq!(format_network_gb(1536.), "1.5");
        assert_eq!(format_network_gb(f64::NAN), "0");
    }
}
