//! `apps/dokploy/server/api/routers/server.ts`

use crate::schema::ServerTime;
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

/// `server.publicIp`: IP pública do servidor de Dokploy.
pub async fn public_ip(client: &Client) -> Result<String> {
    client.query::<Option<String>>("server.publicIp").await.map(Option::unwrap_or_default)
}

/// `server.one(...).enableDockerCleanup` (o que le `ToggleDockerCleanup` dun servidor remoto).
pub async fn enable_docker_cleanup(client: &Client, server_id: &str) -> Result<bool> {
    let server: serde_json::Value = client.query_with("server.one", &[("serverId", server_id)]).await?;
    Ok(server.get("enableDockerCleanup").and_then(serde_json::Value::as_bool).unwrap_or(false))
}

/// `server.allForPermissions` (precisa licenza enterprise).
pub async fn all_for_permissions(client: &Client) -> Result<Vec<crate::schema::organization::ServerForPermissions>> {
    client.query("server.allForPermissions").await
}
