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
