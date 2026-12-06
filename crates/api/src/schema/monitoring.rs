//! Saídas de monitorización: `application.readAppMonitoring` (ficheiros
//! `MONITORING_PATH/<app>/<tipo>.json`), as mensaxes de
//! `/listen-docker-stats-monitoring` e `settings.getDockerDiskUsage`.
//!
//! Os valores déixanse como `Value` porque Dokploy mestura números e texto
//! (`"12.3%"`, `"1.2GiB"`, `readMb: 3.4`) segundo a orixe.

use serde::Deserialize;
use serde_json::Value;

/// `StatsEntry`: `{ value, time }`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct StatsEntry {
    #[serde(default)]
    pub value: Value,
    /// ISO 8601 (`new Date()` serializado).
    #[serde(default)]
    pub time: Option<String>,
}

/// `getAdvancedStats` / `DockerStatsJSON`: o historial gardado de cada métrica.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct AppStats {
    pub cpu: Vec<StatsEntry>,
    pub memory: Vec<StatsEntry>,
    pub block: Vec<StatsEntry>,
    pub network: Vec<StatsEntry>,
    pub disk: Vec<StatsEntry>,
}

/// Unha mensaxe do WS: `{ data: { cpu, memory, disk, network, block } }`.
/// `disk` só vén para `appName = "dokploy"`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct StatsSample {
    pub cpu: Option<StatsEntry>,
    pub memory: Option<StatsEntry>,
    pub block: Option<StatsEntry>,
    pub network: Option<StatsEntry>,
    pub disk: Option<StatsEntry>,
}

/// `settings.getDockerDiskUsage`: unha fila de `docker system df`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerDiskUsage {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub total_count: u64,
    #[serde(default)]
    pub active: u64,
    #[serde(default)]
    pub size: String,
    #[serde(default)]
    pub reclaimable: String,
    #[serde(default)]
    pub size_bytes: f64,
}

/// Un punto de `user.getContainerMetrics` (servizo de monitorización de pago,
/// `apps/monitoring`): `ContainerMetric` de `show-paid-container-monitoring.tsx`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ContainerMetric {
    pub timestamp: String,
    #[serde(rename = "CPU")]
    pub cpu: f64,
    #[serde(rename = "Memory")]
    pub memory: ContainerMemory,
    #[serde(rename = "Network")]
    pub network: ContainerNetwork,
    #[serde(rename = "BlockIO")]
    pub block_io: ContainerBlockIo,
    #[serde(rename = "ID")]
    pub id: String,
    #[serde(rename = "Name")]
    pub name: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ContainerMemory {
    pub percentage: f64,
    pub used: f64,
    pub total: f64,
    pub unit: String,
    pub used_unit: String,
    pub total_unit: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ContainerNetwork {
    pub input: f64,
    pub output: f64,
    pub input_unit: String,
    pub output_unit: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ContainerBlockIo {
    pub read: f64,
    pub write: f64,
    pub read_unit: String,
    pub write_unit: String,
}

/// Un punto de `server.getServerMetrics` (`SystemMetrics` de
/// `paid/servers/show-paid-monitoring.tsx`). O servizo manda as porcentaxes e os GB como
/// texto; Dokploy fai `Number.parseFloat` e aquí xa se lle fai ao deserializar.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ServerMetric {
    pub timestamp: String,
    #[serde(deserialize_with = "parse_float")]
    pub cpu: f64,
    pub cpu_model: String,
    #[serde(deserialize_with = "parse_float")]
    pub cpu_cores: f64,
    #[serde(deserialize_with = "parse_float")]
    pub cpu_physical_cores: f64,
    #[serde(deserialize_with = "parse_float")]
    pub cpu_speed: f64,
    pub os: String,
    pub distro: String,
    pub kernel: String,
    pub arch: String,
    #[serde(deserialize_with = "parse_float")]
    pub mem_used: f64,
    #[serde(rename = "memUsedGB", deserialize_with = "parse_float")]
    pub mem_used_gb: f64,
    #[serde(deserialize_with = "parse_float")]
    pub mem_total: f64,
    #[serde(deserialize_with = "parse_float")]
    pub uptime: f64,
    #[serde(deserialize_with = "parse_float")]
    pub disk_used: f64,
    #[serde(deserialize_with = "parse_float")]
    pub total_disk: f64,
    #[serde(deserialize_with = "parse_float")]
    pub network_in: f64,
    #[serde(deserialize_with = "parse_float")]
    pub network_out: f64,
}

/// `Number.parseFloat` sobre número ou texto (`"12.5"`, `"12.5%"`); `NaN` → 0.
fn parse_float<'de, D: serde::Deserializer<'de>>(de: D) -> Result<f64, D::Error> {
    Ok(match Value::deserialize(de)? {
        Value::Number(n) => n.as_f64().unwrap_or(0.),
        Value::String(s) => js_parse_float(&s),
        _ => 0.,
    })
}

/// O prefixo numérico máis longo que se le coma número, igual que `parseFloat` de JS.
pub fn js_parse_float(s: &str) -> f64 {
    let s = s.trim_start();
    let bytes = s.as_bytes();
    let mut best = None;
    for end in 1..=bytes.len() {
        if !matches!(bytes[end - 1], b'0'..=b'9' | b'+' | b'-' | b'.' | b'e' | b'E') {
            break;
        }
        // "1e" ou "1." non son números en Rust pero si prefixos válidos: segue buscando.
        if let Ok(v) = s[..end].parse::<f64>() {
            best = Some(v);
        }
    }
    best.unwrap_or(0.)
}

#[cfg(test)]
mod tests {
    use super::{ServerMetric, js_parse_float};

    #[test]
    fn parse_float_like_js() {
        assert_eq!(js_parse_float("12.50"), 12.5);
        assert_eq!(js_parse_float(" 3.2%"), 3.2);
        assert_eq!(js_parse_float("1e3x"), 1000.);
        assert_eq!(js_parse_float("abc"), 0.);
        assert_eq!(js_parse_float("-4"), -4.);
    }

    #[test]
    fn server_metric_from_strings_and_numbers() {
        let m: ServerMetric = serde_json::from_value(serde_json::json!({
            "cpu": "12.5", "memUsedGB": "1.5", "memTotal": 8, "cpuCores": 4, "uptime": 3600, "distro": "Ubuntu"
        }))
        .unwrap();
        assert_eq!(m.cpu, 12.5);
        assert_eq!(m.mem_used_gb, 1.5);
        assert_eq!(m.mem_total, 8.);
        assert_eq!(m.cpu_cores, 4.);
        assert_eq!(m.distro, "Ubuntu");
    }
}
