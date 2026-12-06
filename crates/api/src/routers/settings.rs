//! `apps/dokploy/server/api/routers/settings.ts`

use serde_json::{Value, json};

use crate::schema::UpdateData;
use crate::schema::access_log::{DateRange, HourlyData, LogCleanupStatus, StatsLogs, StatsLogsInput};
use crate::schema::settings::{GpuStatus, InfrastructureHealth, PanelPortStatus, TraefikOverview, TraefikPort};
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

/// `settings.updateRemoteServersOnly` (só self-hosted, enterprise).
pub async fn update_remote_servers_only(client: &Client, remote_servers_only: bool) -> Result<()> {
    client
        .mutate::<_, Value>("settings.updateRemoteServersOnly", &json!({ "remoteServersOnly": remote_servers_only }))
        .await
        .map(drop)
}

/// `settings.updateEnforceSSO` (só self-hosted, enterprise).
pub async fn update_enforce_sso(client: &Client, enforce_sso: bool) -> Result<()> {
    client
        .mutate::<_, Value>("settings.updateEnforceSSO", &json!({ "enforceSSO": enforce_sso }))
        .await
        .map(drop)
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

// --- Servidor web (`/dashboard/settings/server`) ---

/// `apiServerSchema`: `{ serverId? }` (sen `serverId` = o servidor de Dokploy).
/// Zod non acepta `null` nun `optional()`, así que se omite.
pub fn server_input(server_id: Option<&str>) -> Value {
    match server_id {
        Some(id) => json!({ "serverId": id }),
        None => json!({}),
    }
}

/// Query con `apiServerSchema`.
async fn query_server<T: serde::de::DeserializeOwned>(client: &Client, procedure: &str, server_id: Option<&str>) -> Result<T> {
    match server_id {
        Some(id) => client.query_with(procedure, &[("serverId", id)]).await,
        None => client.query(procedure).await,
    }
}

/// Mutation que só devolve `true`/nada.
async fn mutate_drop(client: &Client, procedure: &str, input: &Value) -> Result<()> {
    client.mutate::<_, Value>(procedure, input).await.map(drop)
}

/// `settings.health` (`SELECT 1`): o que comproba `/api/health` tras reiniciar servizos.
pub async fn health(client: &Client) -> Result<()> {
    client.query::<Value>("settings.health").await.map(drop)
}

/// `settings.getReleaseTag`: `latest`, `canary`, `feature`...
pub async fn get_release_tag(client: &Client) -> Result<String> {
    client.query::<Option<String>>("settings.getReleaseTag").await.map(Option::unwrap_or_default)
}

pub async fn reload_server(client: &Client) -> Result<()> {
    mutate_drop(client, "settings.reloadServer", &json!({})).await
}

pub async fn clean_all_deployment_queue(client: &Client) -> Result<()> {
    mutate_drop(client, "settings.cleanAllDeploymentQueue", &json!({})).await
}

/// `settings.updateServer`: actualiza a imaxe de Dokploy á última versión.
pub async fn update_server(client: &Client) -> Result<()> {
    mutate_drop(client, "settings.updateServer", &json!({})).await
}

pub async fn check_infrastructure_health(client: &Client) -> Result<InfrastructureHealth> {
    client.query("settings.checkInfrastructureHealth").await
}

pub async fn update_server_ip(client: &Client, server_ip: &str) -> Result<()> {
    mutate_drop(client, "settings.updateServerIp", &json!({ "serverIp": server_ip })).await
}

/// `settings.assignDomainServer`: devolve os hosts con certificados en conflito.
pub async fn assign_domain_server(
    client: &Client,
    host: &str,
    lets_encrypt_email: &str,
    certificate_type: &str,
    https: bool,
) -> Result<Vec<String>> {
    let value: Value = client
        .mutate(
            "settings.assignDomainServer",
            &json!({
                "host": host,
                "letsEncryptEmail": lets_encrypt_email,
                "certificateType": certificate_type,
                "https": https,
            }),
        )
        .await?;
    Ok(value
        .get("certificateConflicts")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default())
}

pub async fn update_docker_cleanup(client: &Client, enable: bool, server_id: Option<&str>) -> Result<()> {
    let mut input = server_input(server_id);
    input["enableDockerCleanup"] = json!(enable);
    mutate_drop(client, "settings.updateDockerCleanup", &input).await
}

pub async fn get_panel_port_status(client: &Client) -> Result<Option<PanelPortStatus>> {
    client.query("settings.getPanelPortStatus").await
}

pub async fn toggle_panel_port(client: &Client, enable: bool) -> Result<()> {
    mutate_drop(client, "settings.togglePanelPort", &json!({ "enable": enable })).await
}

pub async fn reload_traefik(client: &Client, server_id: Option<&str>) -> Result<()> {
    mutate_drop(client, "settings.reloadTraefik", &server_input(server_id)).await
}

pub async fn have_traefik_dashboard_port_enabled(client: &Client, server_id: Option<&str>) -> Result<bool> {
    query_server(client, "settings.haveTraefikDashboardPortEnabled", server_id).await
}

pub async fn toggle_dashboard(client: &Client, enable: bool, server_id: Option<&str>) -> Result<()> {
    let mut input = server_input(server_id);
    input["enableDashboard"] = json!(enable);
    mutate_drop(client, "settings.toggleDashboard", &input).await
}

pub async fn read_traefik_env(client: &Client, server_id: Option<&str>) -> Result<String> {
    query_server::<Option<String>>(client, "settings.readTraefikEnv", server_id)
        .await
        .map(Option::unwrap_or_default)
}

pub async fn write_traefik_env(client: &Client, env: &str, server_id: Option<&str>) -> Result<()> {
    let mut input = server_input(server_id);
    input["env"] = json!(env);
    mutate_drop(client, "settings.writeTraefikEnv", &input).await
}

pub async fn get_traefik_ports(client: &Client, server_id: Option<&str>) -> Result<Vec<TraefikPort>> {
    query_server(client, "settings.getTraefikPorts", server_id).await
}

pub async fn update_traefik_ports(client: &Client, ports: &[TraefikPort], server_id: Option<&str>) -> Result<()> {
    let mut input = server_input(server_id);
    input["additionalPorts"] = serde_json::to_value(ports)?;
    mutate_drop(client, "settings.updateTraefikPorts", &input).await
}

pub async fn get_traefik_overview(client: &Client, server_id: Option<&str>) -> Result<TraefikOverview> {
    query_server(client, "settings.getTraefikOverview", server_id).await
}

pub async fn update_traefik(client: &Client, server_id: Option<&str>) -> Result<()> {
    mutate_drop(client, "settings.updateTraefik", &server_input(server_id)).await
}

/// `settings.certificateConflicts`: hosts cun certificado vello de Let's Encrypt.
/// Non existe en Dokploy v0.31.8 (a app non o chama: ver `fix_certificate_conflicts.rs`).
pub async fn certificate_conflicts(client: &Client, server_id: Option<&str>) -> Result<Vec<String>> {
    query_server::<Option<Vec<String>>>(client, "settings.certificateConflicts", server_id)
        .await
        .map(Option::unwrap_or_default)
}

/// `settings.fixCertificateConflicts`: devolve os hosts arranxados.
/// Non existe en Dokploy v0.31.8 (a app non o chama: ver `fix_certificate_conflicts.rs`).
pub async fn fix_certificate_conflicts(client: &Client, hosts: &[String], server_id: Option<&str>) -> Result<Vec<String>> {
    let mut input = server_input(server_id);
    input["hosts"] = json!(hosts);
    client
        .mutate::<_, Option<Vec<String>>>("settings.fixCertificateConflicts", &input)
        .await
        .map(Option::unwrap_or_default)
}

/// `settings.clean*` (`cleanUnusedImages`, `cleanUnusedVolumes`, `cleanStoppedContainers`,
/// `cleanDockerBuilder`, `cleanAll`): `procedure` sen o prefixo `settings.`.
pub async fn clean(client: &Client, procedure: &str, server_id: Option<&str>) -> Result<()> {
    mutate_drop(client, &format!("settings.{procedure}"), &server_input(server_id)).await
}

pub async fn clean_monitoring(client: &Client) -> Result<()> {
    mutate_drop(client, "settings.cleanMonitoring", &json!({})).await
}

pub async fn check_gpu_status(client: &Client, server_id: Option<&str>) -> Result<GpuStatus> {
    query_server(client, "settings.checkGPUStatus", server_id).await
}

pub async fn setup_gpu(client: &Client, server_id: Option<&str>) -> Result<()> {
    mutate_drop(client, "settings.setupGPU", &server_input(server_id)).await
}

/// `settings.updateBuildsConcurrency` (só self-hosted).
pub async fn update_builds_concurrency(client: &Client, builds_concurrency: u32) -> Result<()> {
    client
        .mutate::<_, Value>("settings.updateBuildsConcurrency", &json!({ "buildsConcurrency": builds_concurrency }))
        .await
        .map(drop)
}
