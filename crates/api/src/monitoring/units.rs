//! ≈ `packages/server/src/monitoring/units.ts`: unidades de I/O de `docker stats`.

use serde_json::Value;

/// `IO_UNIT_FACTORS`: factor para pasar cada unidade a MB (decimais).
fn unit_factor(unit: &str) -> f64 {
    match unit {
        "B" => 1. / 1e6,
        "kB" | "KB" => 1e-3,
        "MB" => 1.,
        "GB" => 1e3,
        "TB" => 1e6,
        "KiB" => 1024. / 1e6,
        "MiB" => 1024f64.powi(2) / 1e6,
        "GiB" => 1024f64.powi(3) / 1e6,
        "TiB" => 1024f64.powi(4) / 1e6,
        _ => 1.,
    }
}

/// `Number.parseFloat`: o número do principio do texto (ou `None`).
pub fn parse_float(value: &str) -> Option<f64> {
    let value = value.trim_start();
    let end = value
        .char_indices()
        .take_while(|&(i, c)| c.is_ascii_digit() || c == '.' || (i == 0 && (c == '-' || c == '+')))
        .map(|(i, c)| i + c.len_utf8())
        .last()?;
    value[..end].parse().ok()
}

/// `toMb(value)`: número tal cal; texto co seu sufixo (`"1.5GiB"`) convertido a MB.
pub fn to_mb(value: &Value) -> f64 {
    match value {
        Value::Number(n) => n.as_f64().unwrap_or(0.),
        Value::String(s) => {
            let Some(parsed) = parse_float(s) else { return 0. };
            let unit: String = s.chars().filter(|c| !c.is_ascii_digit() && *c != '.' && !c.is_whitespace()).collect();
            parsed * unit_factor(&unit)
        }
        _ => 0.,
    }
}

/// `formatMb(value)`: `"1.23 GB"`, `"12.00 MB"` ou `"3.40 kB"`.
pub fn format_mb(value: &Value) -> String {
    let mb = to_mb(value);
    if mb >= 1000. {
        format!("{:.2} GB", mb / 1000.)
    } else if mb < 0.01 && mb > 0. {
        format!("{:.2} kB", mb * 1000.)
    } else {
        format!("{mb:.2} MB")
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn like_units_ts() {
        assert_eq!(to_mb(&json!(12.5)), 12.5);
        assert_eq!(to_mb(&json!("1.5GB")), 1500.);
        assert!((to_mb(&json!("1MiB")) - 1.048576).abs() < 1e-9);
        assert_eq!(to_mb(&json!("")), 0.);
        assert_eq!(format_mb(&json!(1234.)), "1.23 GB");
        assert_eq!(format_mb(&json!(0.005)), "5.00 kB");
        assert_eq!(format_mb(&json!(0)), "0.00 MB");
        assert_eq!(parse_float("12.34%"), Some(12.34));
        assert_eq!(parse_float("abc"), None);
    }
}
