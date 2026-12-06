//! `apps/dokploy/server/api/routers/server.ts`

use futures::channel::mpsc::UnboundedSender;
use serde_json::{Value, json};

use crate::schema::ServerTime;
use crate::schema::server::{
    ConnectCommand, ConnectedServer, MetricsConfig, RemovedServer, Server, ServerInput, ServerService,
    ServerValidation,
};
use crate::{Client, Result};

pub async fn get_server_time(client: &Client) -> Result<ServerTime> {
    client.query("server.getServerTime").await
}

/// `server.withSSHKey`: servidores remotos (para o filtro "Viewing server").
pub async fn with_ssh_key(client: &Client) -> Result<Vec<crate::schema::docker::ServerSummary>> {
    client.query("server.withSSHKey").await
}

/// `server.withSSHKey` coa forma que usan Schedules e Sandboxes.
pub async fn with_ssh_key_options(client: &Client) -> Result<Vec<crate::schema::ServerOption>> {
    client.query("server.withSSHKey").await
}

/// `server.buildServers`: servidores de tipo `build` activos.
pub async fn build_servers(client: &Client) -> Result<Vec<crate::schema::ServerOption>> {
    client.query("server.buildServers").await
}

/// `server.all`
pub async fn all(client: &Client) -> Result<Vec<Server>> {
    client.query("server.all").await
}

/// `server.one` (con `sshKey` sen a parte privada e `isCloudServer`).
pub async fn one(client: &Client, server_id: &str) -> Result<Server> {
    client.query_with("server.one", &[("serverId", server_id)]).await
}

/// `server.getDefaultCommand`: o script de setup por defecto.
pub async fn get_default_command(client: &Client, server_id: &str) -> Result<String> {
    client.query_with("server.getDefaultCommand", &[("serverId", server_id)]).await
}

/// `server.getServices`: servizos que corren no servidor.
pub async fn get_services(client: &Client, server_id: &str) -> Result<Vec<ServerService>> {
    client.query_with("server.getServices", &[("serverId", server_id)]).await
}

/// `server.create`
pub async fn create(client: &Client, input: &ServerInput) -> Result<()> {
    client.mutate::<_, Value>("server.create", input).await.map(drop)
}

/// `server.update` (`serverId` e, opcional, `command`).
pub async fn update(client: &Client, input: &ServerInput) -> Result<()> {
    client.mutate::<_, Value>("server.update", input).await.map(drop)
}

/// `server.remove`
pub async fn remove(client: &Client, server_id: &str) -> Result<RemovedServer> {
    client.mutate("server.remove", &json!({ "serverId": server_id })).await
}

/// `server.setupWithLogs`: subscription polo WebSocket `/drawer-logs`, unha liña por mensaxe.
pub async fn setup_with_logs(client: &Client, server_id: &str, tx: UnboundedSender<String>) -> Result<()> {
    crate::wss::drawer_logs::subscribe(client, "server.setupWithLogs", &json!({ "serverId": server_id }), tx).await
}

/// `server.validate`
pub async fn validate(client: &Client, server_id: &str) -> Result<ServerValidation> {
    client.query_with("server.validate", &[("serverId", server_id)]).await
}

/// `server.setupMonitoring`
pub async fn setup_monitoring(client: &Client, server_id: &str, metrics_config: &MetricsConfig) -> Result<()> {
    client
        .mutate::<_, Value>(
            "server.setupMonitoring",
            &json!({ "serverId": server_id, "metricsConfig": metrics_config }),
        )
        .await
        .map(drop)
}

/// `server.generateConnectCommand` (pola ruta tRPC: é recente e pode non estar na API REST).
pub async fn generate_connect_command(
    client: &Client,
    name: &str,
    description: Option<&str>,
    server_type: &str,
    enable_docker_cleanup: bool,
) -> Result<ConnectCommand> {
    let mut input = json!({
        "name": name,
        "serverType": server_type,
        "enableDockerCleanup": enable_docker_cleanup,
    });
    if let Some(description) = description {
        input["description"] = description.into();
    }
    client.trpc_mutate("server.generateConnectCommand", &input).await
}

/// `server.connectStatus`: o servidor xa rexistrado con esa chave, ou `None`.
pub async fn connect_status(client: &Client, ssh_key_id: &str) -> Result<Option<ConnectedServer>> {
    client.trpc_query("server.connectStatus", &json!({ "sshKeyId": ssh_key_id })).await
}

/// `server.publicIp`: IP pública do servidor de Dokploy.
pub async fn public_ip(client: &Client) -> Result<String> {
    client.query::<Option<String>>("server.publicIp").await.map(Option::unwrap_or_default)
}

/// `server.one(...).enableDockerCleanup` (o que le `ToggleDockerCleanup` dun servidor remoto).
pub async fn enable_docker_cleanup(client: &Client, server_id: &str) -> Result<bool> {
    one(client, server_id).await.map(|s| s.enable_docker_cleanup)
}

/// `server.allForPermissions` (precisa licenza enterprise).
pub async fn all_for_permissions(client: &Client) -> Result<Vec<crate::schema::organization::ServerForPermissions>> {
    client.query("server.allForPermissions").await
}

/// `server.getServerMetrics`: métricas do servidor co servizo de monitorización (de pago).
pub async fn get_server_metrics(
    client: &Client,
    url: &str,
    token: &str,
    data_points: &str,
) -> Result<Vec<crate::schema::monitoring::ServerMetric>> {
    client
        .query_with("server.getServerMetrics", &[("url", url), ("token", token), ("dataPoints", data_points)])
        .await
}

/// `server.count`: servidores do plan (os que conta a facturación de cloud).
pub async fn count(client: &Client) -> Result<u32> {
    client.query("server.count").await
}

/// `server.updateBuildsConcurrency`
pub async fn update_builds_concurrency(client: &Client, server_id: &str, builds_concurrency: u32) -> Result<()> {
    client
        .mutate::<_, Value>(
            "server.updateBuildsConcurrency",
            &json!({ "serverId": server_id, "buildsConcurrency": builds_concurrency }),
        )
        .await
        .map(drop)
}
