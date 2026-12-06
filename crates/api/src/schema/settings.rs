//! Saídas de procedures que non son táboas (`settings.*`, `server.getServerTime`, `project.homeStats`).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// `settings.getUpdateData`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateData {
    #[serde(default)]
    pub latest_version: Option<String>,
    #[serde(default)]
    pub update_available: bool,
}

/// `server.getServerTime`
#[derive(Debug, Clone, Deserialize)]
pub struct ServerTime {
    pub time: DateTime<Utc>,
    pub timezone: String,
}

/// `project.homeStats`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct HomeStats {
    pub projects: u32,
    pub environments: u32,
    pub applications: u32,
    pub compose: u32,
    pub databases: u32,
    pub services: u32,
    pub status: StatusBreakdown,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct StatusBreakdown {
    pub running: u32,
    pub error: u32,
    pub idle: u32,
}

/// `settings.readDirectories`: árbore de `/etc/dokploy/traefik` (`TreeDataItem`).
#[derive(Debug, Clone, Deserialize)]
pub struct TreeItem {
    /// Ruta absoluta do ficheiro ou directorio.
    pub id: String,
    pub name: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub children: Vec<TreeItem>,
}

impl TreeItem {
    pub fn is_dir(&self) -> bool {
        self.kind == "directory"
    }
}

/// `settings.getWebServerSettings` (só os campos que usa a UI).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebServerSettings {
    #[serde(default)]
    pub remote_servers_only: bool,
    #[serde(default, rename = "enforceSSO")]
    pub enforce_sso: bool,
    #[serde(default)]
    pub server_ip: Option<String>,
    /// Dominio do panel.
    #[serde(default)]
    pub host: Option<String>,
    #[serde(default)]
    pub https: Option<bool>,
    /// `letsencrypt` | `none` | `custom`
    #[serde(default)]
    pub certificate_type: Option<String>,
    #[serde(default)]
    pub lets_encrypt_email: Option<String>,
    #[serde(default)]
    pub enable_docker_cleanup: bool,
    /// `metricsConfig` (o `SetupMonitoring` do servidor de Dokploy).
    #[serde(default)]
    pub metrics_config: Option<crate::schema::server::MetricsConfig>,
    /// Builds simultáneos no servidor de Dokploy (`settings/deployments`).
    #[serde(default)]
    pub builds_concurrency: Option<u32>,
}

/// Porto adicional de Traefik (`settings.getTraefikPorts` / `updateTraefikPorts`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraefikPort {
    pub target_port: u32,
    pub published_port: u32,
    /// `tcp` | `udp` | `sctp`
    pub protocol: String,
}

/// `settings.getTraefikOverview`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TraefikOverview {
    /// Estado do contedor (`running`, `restarting`...); `None` se non existe.
    pub state: Option<String>,
    pub started_at: Option<String>,
    pub image: Option<String>,
    pub current_version: Option<String>,
    pub recommended_version: String,
    /// `up-to-date` | `outdated` | `newer` | `custom` | `unknown` | `not-found`
    pub version_status: String,
    pub is_updating: bool,
    pub last_update_error: Option<String>,
}

/// Un servizo de `settings.checkInfrastructureHealth`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ServiceStatus {
    /// `healthy` | `unhealthy`
    pub status: String,
    pub message: Option<String>,
}

impl ServiceStatus {
    pub fn healthy(&self) -> bool {
        self.status == "healthy"
    }
}

/// `settings.checkInfrastructureHealth`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct InfrastructureHealth {
    pub postgres: ServiceStatus,
    pub traefik: ServiceStatus,
}

/// `settings.getPanelPortStatus` (porto 3000 do panel).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PanelPortStatus {
    pub enabled: bool,
    pub panel_host: Option<String>,
    pub accessed_via_panel_host: bool,
    pub recovery_command: String,
}

/// `settings.checkGPUStatus`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GpuStatus {
    pub driver_installed: bool,
    pub driver_version: Option<String>,
    pub gpu_model: Option<String>,
    pub runtime_installed: bool,
    pub runtime_configured: bool,
    pub cuda_support: bool,
    pub cuda_version: Option<String>,
    pub memory_info: Option<String>,
    #[serde(rename = "availableGPUs")]
    pub available_gpus: u32,
    pub swarm_enabled: bool,
    pub gpu_resources: u32,
}
