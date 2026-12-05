//! `packages/server/src/db/schema/server.ts`.

use serde::{Deserialize, Serialize};

/// Elemento de `server.withSSHKey`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerOption {
    pub server_id: String,
    pub name: String,
    #[serde(default)]
    pub ip_address: String,
}

/// `server.all` / `server.one`: o servidor remoto enteiro.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Server {
    pub server_id: String,
    pub name: String,
    pub description: Option<String>,
    pub ip_address: String,
    pub port: u32,
    pub username: String,
    pub app_name: String,
    pub enable_docker_cleanup: bool,
    pub builds_concurrency: u32,
    pub created_at: String,
    /// `"active"` / `"inactive"`.
    pub server_status: String,
    /// `"deploy"` / `"build"`.
    pub server_type: String,
    pub command: String,
    pub ssh_key_id: Option<String>,
    pub metrics_config: MetricsConfig,
    pub is_cloud_server: bool,
    /// Só en `server.one`: a chave sen a parte privada.
    pub ssh_key: Option<ServerSshKey>,
}

impl Server {
    pub fn is_build(&self) -> bool {
        self.server_type == "build"
    }
}

/// `server.one.sshKey` (`redactServerSshKey`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ServerSshKey {
    pub name: String,
    pub public_key: String,
}

/// `metricsConfig` (o mesmo en `server` e en `webServerSettings`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MetricsConfig {
    pub server: ServerMetricsConfig,
    pub containers: ContainersMetricsConfig,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ServerMetricsConfig {
    pub refresh_rate: f64,
    pub port: f64,
    pub token: String,
    pub url_callback: String,
    pub retention_days: f64,
    pub cron_job: String,
    pub thresholds: Thresholds,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Thresholds {
    pub cpu: f64,
    pub memory: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ContainersMetricsConfig {
    pub refresh_rate: f64,
    pub services: MetricsServices,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MetricsServices {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
}

/// `apiCreateServer` / `apiUpdateServer` (con `serverId` e `command` ao actualizar).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_id: Option<String>,
    pub name: String,
    pub description: String,
    pub ip_address: String,
    pub port: u32,
    pub username: String,
    pub ssh_key_id: String,
    pub server_type: String,
    pub enable_docker_cleanup: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
}

impl ServerInput {
    /// `{ ...server, command }` de `EditScript`.
    pub fn from_server(server: &Server) -> Self {
        Self {
            server_id: Some(server.server_id.clone()),
            name: server.name.clone(),
            description: server.description.clone().unwrap_or_default(),
            ip_address: server.ip_address.clone(),
            port: server.port,
            username: server.username.clone(),
            ssh_key_id: server.ssh_key_id.clone().unwrap_or_default(),
            server_type: server.server_type.clone(),
            enable_docker_cleanup: server.enable_docker_cleanup,
            command: Some(server.command.clone()),
        }
    }
}

/// `server.remove`: o servidor borrado e o aviso de Vector, se o houbo.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RemovedServer {
    pub vector_agent_removal_warning: Option<String>,
}

/// Elemento de `server.getServices`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerService {
    pub id: String,
    /// `application`, `compose`, `postgres`...
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    pub url: String,
}

/// `server.validate`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ServerValidation {
    pub docker: ToolStatus,
    pub rclone: ToolStatus,
    pub nixpacks: ToolStatus,
    pub buildpacks: ToolStatus,
    pub railpack: ToolStatus,
    pub traefik: ToolStatus,
    pub is_dokploy_network_installed: bool,
    pub is_swarm_installed: bool,
    pub is_main_directory_installed: bool,
    pub privilege_mode: String,
    pub docker_group_member: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ToolStatus {
    pub enabled: bool,
    pub version: String,
}

/// `settings.checkGPUStatus`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GpuStatus {
    pub driver_installed: bool,
    pub driver_version: Option<String>,
    pub gpu_model: Option<String>,
    pub runtime_installed: bool,
    pub runtime_configured: bool,
    pub cuda_support: Option<bool>,
    pub cuda_version: Option<String>,
    pub memory_info: Option<String>,
    #[serde(rename = "availableGPUs")]
    pub available_gpus: u32,
    pub swarm_enabled: bool,
    pub gpu_resources: u32,
}

/// `server.generateConnectCommand`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectCommand {
    pub token: String,
    pub ssh_key_id: String,
    /// Segundos unix.
    pub expires_at: i64,
}

/// `server.connectStatus` cando o servidor xa se rexistrou.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectedServer {
    pub server_id: String,
    pub name: String,
    #[serde(default)]
    pub ip_address: String,
}
