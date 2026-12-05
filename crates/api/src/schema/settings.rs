//! Saídas de procedures que non son táboas (`settings.*`, `server.getServerTime`, `project.homeStats`).

use chrono::{DateTime, Utc};
use serde::Deserialize;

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
    #[serde(default)]
    pub enable_docker_cleanup: bool,
    #[serde(default)]
    pub enforce_sso: bool,
    #[serde(default)]
    pub builds_concurrency: Option<u32>,
    #[serde(default)]
    pub metrics_config: Option<crate::schema::server::MetricsConfig>,
}
