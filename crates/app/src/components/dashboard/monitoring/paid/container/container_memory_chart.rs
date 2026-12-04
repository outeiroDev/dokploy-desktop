//! ≈ `paid/container/container-memory-chart.tsx`

use dokploy_api::schema::monitoring::ContainerMetric;
use gpui_kit::*;

use super::container_chart::{Series, container_chart};
use crate::globals::color;

/// `toLocaleString("en-US", { minimumFractionDigits: 1, maximumFractionDigits: 2 })`
pub fn format_memory_value(value: f64) -> String {
    let rounded = (value * 100.).round() / 100.;
    let text = format!("{rounded:.2}");
    let text = text.strip_suffix('0').unwrap_or(&text).to_string();
    // Separador de miles.
    let (int, frac) = text.split_once('.').unwrap_or((&text, ""));
    let negative = int.starts_with('-');
    let digits = int.trim_start_matches('-');
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    format!("{}{grouped}.{frac}", if negative { "-" } else { "" })
}

/// `${used}${usedUnit} / ${total}${totalUnit}`
fn usage(m: &ContainerMetric) -> String {
    format!(
        "{}{} / {}{}",
        format_memory_value(m.memory.used),
        m.memory.used_unit,
        format_memory_value(m.memory.total),
        m.memory.total_unit
    )
}

pub fn container_memory_chart(data: &[ContainerMetric]) -> Div {
    let latest = data.last().map_or_else(|| "0 / 0 B".into(), usage);
    let usages: Vec<String> = data.iter().map(usage).collect();
    container_chart(
        "container-memory-chart",
        "Memory",
        format!("Memory Usage: {latest}"),
        data.iter().map(|m| m.timestamp.clone()).collect(),
        vec![Series {
            label: "Memory",
            color: color::chart_2(),
            top_opacity: 0.8,
            values: data.iter().map(|m| m.memory.percentage).collect(),
        }],
        true,
        move |_, ix, v| format!("{v}% · {}", usages.get(ix).cloned().unwrap_or_default()),
    )
}

#[cfg(test)]
mod tests {
    use super::format_memory_value;

    #[test]
    fn like_to_locale_string() {
        assert_eq!(format_memory_value(1.), "1.0");
        assert_eq!(format_memory_value(1.256), "1.26");
        assert_eq!(format_memory_value(1234.5), "1,234.5");
    }
}
