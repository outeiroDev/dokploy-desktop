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
