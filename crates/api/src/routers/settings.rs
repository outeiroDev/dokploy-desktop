//! `apps/dokploy/server/api/routers/settings.ts`

use crate::schema::UpdateData;
use crate::schema::access_log::{DateRange, HourlyData, LogCleanupStatus, StatsLogs, StatsLogsInput};
use crate::{Client, Result};

pub async fn get_dokploy_version(client: &Client) -> Result<String> {
    client.query("settings.getDokployVersion").await
}

pub async fn is_cloud(client: &Client) -> Result<bool> {
    client.query("settings.isCloud").await
}

/// En Dokploy é unha mutation (consulta o rexistro de versións).
pub async fn get_update_data(client: &Client) -> Result<UpdateData> {
    client.mutate("settings.getUpdateData", &serde_json::Map::new()).await
}

/// `settings.getDockerDiskUsage` (`docker system df`).
pub async fn get_docker_disk_usage(
    client: &Client,
) -> Result<Vec<crate::schema::monitoring::DockerDiskUsage>> {
    client.query("settings.getDockerDiskUsage").await
}

/// `settings.haveActivateRequests`: access log de Traefik activado.
pub async fn have_activate_requests(client: &Client) -> Result<bool> {
    client.query("settings.haveActivateRequests").await
}

/// `settings.toggleRequests` (hai que recargar Traefik despois).
pub async fn toggle_requests(client: &Client, enable: bool) -> Result<()> {
    client
        .mutate::<_, serde_json::Value>("settings.toggleRequests", &serde_json::json!({ "enable": enable }))
        .await
        .map(drop)
}

pub async fn get_log_cleanup_status(client: &Client) -> Result<LogCleanupStatus> {
    client.query("settings.getLogCleanupStatus").await
}

/// `settings.updateLogCleanup` (`null` detén a limpeza).
pub async fn update_log_cleanup(client: &Client, cron_expression: Option<&str>) -> Result<()> {
    client
        .mutate::<_, serde_json::Value>(
            "settings.updateLogCleanup",
            &serde_json::json!({ "cronExpression": cron_expression }),
        )
        .await
        .map(drop)
}

/// `settings.readStatsLogs` (só pola ruta tRPC: non está na API REST).
pub async fn read_stats_logs(client: &Client, input: &StatsLogsInput) -> Result<StatsLogs> {
    client.trpc_query("settings.readStatsLogs", input).await
}

/// `settings.readStats`: peticións por hora (só pola ruta tRPC).
pub async fn read_stats(client: &Client, date_range: Option<&DateRange>) -> Result<Vec<HourlyData>> {
    let mut input = serde_json::Map::new();
    if let Some(range) = date_range {
        input.insert("dateRange".into(), serde_json::to_value(range)?);
    }
    client.trpc_query("settings.readStats", &input).await
}

pub async fn get_web_server_settings(
    client: &Client,
) -> Result<Option<crate::schema::WebServerSettings>> {
    client.query("settings.getWebServerSettings").await
}

/// Árbore de `/etc/dokploy/traefik` (no servidor indicado ou no de Dokploy).
pub async fn read_directories(
    client: &Client,
    server_id: Option<&str>,
) -> Result<Vec<crate::schema::TreeItem>> {
    match server_id {
        Some(id) => client.query_with("settings.readDirectories", &[("serverId", id)]).await,
        None => client.query("settings.readDirectories").await,
    }
}

pub async fn read_traefik_file(client: &Client, path: &str, server_id: Option<&str>) -> Result<String> {
    let mut input = vec![("path", path)];
    if let Some(id) = server_id {
        input.push(("serverId", id));
    }
    let content: Option<String> = client.query_with("settings.readTraefikFile", &input).await?;
    Ok(content.unwrap_or_default())
}

pub async fn update_traefik_file(
    client: &Client,
    path: &str,
    traefik_config: &str,
    server_id: Option<&str>,
) -> Result<()> {
    client
        .mutate::<_, serde_json::Value>(
            "settings.updateTraefikFile",
            &serde_json::json!({ "path": path, "traefikConfig": traefik_config, "serverId": server_id }),
        )
        .await
        .map(drop)
}

/// `settings.getIp`: IP do servidor de Dokploy.
pub async fn get_ip(client: &Client) -> Result<String> {
    client.query::<Option<String>>("settings.getIp").await.map(Option::unwrap_or_default)
}

/// `{ serverId? }` (`apiServerSchema`): zod non acepta `null`, así que a clave vai só se hai servidor.
pub fn server_input(server_id: Option<&str>) -> serde_json::Map<String, serde_json::Value> {
    let mut input = serde_json::Map::new();
    if let Some(id) = server_id {
        input.insert("serverId".into(), id.into());
    }
    input
}

async fn mutate_on(client: &Client, procedure: &str, server_id: Option<&str>) -> Result<()> {
    client
        .mutate::<_, serde_json::Value>(procedure, &server_input(server_id))
        .await
        .map(drop)
}

/// `settings.checkGPUStatus`
pub async fn check_gpu_status(client: &Client, server_id: Option<&str>) -> Result<crate::schema::server::GpuStatus> {
    match server_id {
        Some(id) => client.query_with("settings.checkGPUStatus", &[("serverId", id)]).await,
        None => client.query("settings.checkGPUStatus").await,
    }
}

/// `settings.setupGPU`
pub async fn setup_gpu(client: &Client, server_id: Option<&str>) -> Result<()> {
    mutate_on(client, "settings.setupGPU", server_id).await
}

pub async fn clean_unused_images(client: &Client, server_id: Option<&str>) -> Result<()> {
    mutate_on(client, "settings.cleanUnusedImages", server_id).await
}

pub async fn clean_unused_volumes(client: &Client, server_id: Option<&str>) -> Result<()> {
    mutate_on(client, "settings.cleanUnusedVolumes", server_id).await
}

pub async fn clean_stopped_containers(client: &Client, server_id: Option<&str>) -> Result<()> {
    mutate_on(client, "settings.cleanStoppedContainers", server_id).await
}

pub async fn clean_docker_builder(client: &Client, server_id: Option<&str>) -> Result<()> {
    mutate_on(client, "settings.cleanDockerBuilder", server_id).await
}

/// `settings.cleanMonitoring` (só no servidor de Dokploy).
pub async fn clean_monitoring(client: &Client) -> Result<()> {
    mutate_on(client, "settings.cleanMonitoring", None).await
}

pub async fn clean_all(client: &Client, server_id: Option<&str>) -> Result<()> {
    mutate_on(client, "settings.cleanAll", server_id).await
}

/// `settings.reloadTraefik`
pub async fn reload_traefik(client: &Client, server_id: Option<&str>) -> Result<()> {
    mutate_on(client, "settings.reloadTraefik", server_id).await
}

/// `settings.reloadServer` (o servidor de Dokploy).
pub async fn reload_server(client: &Client) -> Result<()> {
    mutate_on(client, "settings.reloadServer", None).await
}

/// `settings.cleanAllDeploymentQueue`
pub async fn clean_all_deployment_queue(client: &Client) -> Result<()> {
    mutate_on(client, "settings.cleanAllDeploymentQueue", None).await
}

/// `settings.toggleDashboard`: recrea Traefik co porto 8080 aberto ou pechado.
pub async fn toggle_dashboard(client: &Client, enable_dashboard: bool, server_id: Option<&str>) -> Result<()> {
    let mut input = server_input(server_id);
    input.insert("enableDashboard".into(), enable_dashboard.into());
    client
        .mutate::<_, serde_json::Value>("settings.toggleDashboard", &input)
        .await
        .map(drop)
}

/// `settings.haveTraefikDashboardPortEnabled`
pub async fn have_traefik_dashboard_port_enabled(client: &Client, server_id: Option<&str>) -> Result<bool> {
    match server_id {
        Some(id) => {
            client
                .query_with("settings.haveTraefikDashboardPortEnabled", &[("serverId", id)])
                .await
        }
        None => client.query("settings.haveTraefikDashboardPortEnabled").await,
    }
}

/// `settings.certificateConflicts`: hosts cun certificado vello de Let's Encrypt (ruta tRPC).
pub async fn certificate_conflicts(client: &Client, server_id: Option<&str>) -> Result<Vec<String>> {
    client
        .trpc_query("settings.certificateConflicts", &server_input(server_id))
        .await
}

/// `settings.fixCertificateConflicts`: devolve os hosts arranxados (ruta tRPC).
pub async fn fix_certificate_conflicts(
    client: &Client,
    server_id: Option<&str>,
    hosts: &[String],
) -> Result<Vec<String>> {
    let mut input = server_input(server_id);
    input.insert("hosts".into(), hosts.into());
    client.trpc_mutate("settings.fixCertificateConflicts", &input).await
}

/// `settings.updateDockerCleanup`
pub async fn update_docker_cleanup(client: &Client, enable_docker_cleanup: bool, server_id: Option<&str>) -> Result<()> {
    let mut input = server_input(server_id);
    input.insert("enableDockerCleanup".into(), enable_docker_cleanup.into());
    client
        .mutate::<_, serde_json::Value>("settings.updateDockerCleanup", &input)
        .await
        .map(drop)
}

/// `settings.updateEnforceSSO`
pub async fn update_enforce_sso(client: &Client, enforce_sso: bool) -> Result<()> {
    client
        .mutate::<_, serde_json::Value>("settings.updateEnforceSSO", &serde_json::json!({ "enforceSSO": enforce_sso }))
        .await
        .map(drop)
}

/// `settings.updateRemoteServersOnly`
pub async fn update_remote_servers_only(client: &Client, remote_servers_only: bool) -> Result<()> {
    client
        .mutate::<_, serde_json::Value>(
            "settings.updateRemoteServersOnly",
            &serde_json::json!({ "remoteServersOnly": remote_servers_only }),
        )
        .await
        .map(drop)
}

/// `settings.updateBuildsConcurrency` (servidor de Dokploy).
pub async fn update_builds_concurrency(client: &Client, builds_concurrency: u32) -> Result<()> {
    client
        .mutate::<_, serde_json::Value>(
            "settings.updateBuildsConcurrency",
            &serde_json::json!({ "buildsConcurrency": builds_concurrency }),
        )
        .await
        .map(drop)
}

/// `settings.health` (o `/api/health` que consulta `useHealthCheckAfterMutation`).
pub async fn health(client: &Client) -> Result<()> {
    client.query::<serde_json::Value>("settings.health").await.map(drop)
}
