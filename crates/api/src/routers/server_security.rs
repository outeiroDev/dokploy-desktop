//! `apps/dokploy/server/api/routers/server-security.ts` (`serverSecurity.*`).
//!
//! Van pola ruta nativa de tRPC: o router é recente e non sempre está na API REST.

use serde_json::{Value, json};

use crate::schema::server_security::{ExposedPorts, Fail2banStatus, PendingUpdates, ServerActivity, SshSecurity};
use crate::{Client, Result};

async fn query<T: serde::de::DeserializeOwned>(client: &Client, procedure: &str, server_id: &str) -> Result<T> {
    client.trpc_query(procedure, &json!({ "serverId": server_id })).await
}

async fn mutate(client: &Client, procedure: &str, input: Value) -> Result<()> {
    client.trpc_mutate::<_, Value>(procedure, &input).await.map(drop)
}

pub async fn fail2ban_status(client: &Client, server_id: &str) -> Result<Fail2banStatus> {
    query(client, "serverSecurity.fail2banStatus", server_id).await
}

/// `bantime`/`findtime` en segundos (`bantime = -1`: permanente).
pub async fn configure_fail2ban(
    client: &Client,
    server_id: &str,
    bantime: i64,
    findtime: i64,
    maxretry: i64,
    ignoreip: &[String],
) -> Result<()> {
    mutate(
        client,
        "serverSecurity.configureFail2ban",
        json!({ "serverId": server_id, "bantime": bantime, "findtime": findtime, "maxretry": maxretry, "ignoreip": ignoreip }),
    )
    .await
}

pub async fn set_fail2ban_enabled(client: &Client, server_id: &str, enabled: bool) -> Result<()> {
    mutate(client, "serverSecurity.setFail2banEnabled", json!({ "serverId": server_id, "enabled": enabled })).await
}

pub async fn ban_ip(client: &Client, server_id: &str, ip: &str) -> Result<()> {
    mutate(client, "serverSecurity.banIp", json!({ "serverId": server_id, "ip": ip })).await
}

pub async fn unban_ip(client: &Client, server_id: &str, jail: &str, ip: &str) -> Result<()> {
    mutate(client, "serverSecurity.unbanIp", json!({ "serverId": server_id, "jail": jail, "ip": ip })).await
}

pub async fn exposed_ports(client: &Client, server_id: &str) -> Result<ExposedPorts> {
    query(client, "serverSecurity.exposedPorts", server_id).await
}

pub async fn ssh_security(client: &Client, server_id: &str) -> Result<SshSecurity> {
    query(client, "serverSecurity.sshSecurity", server_id).await
}

pub async fn update_ssh_settings(
    client: &Client,
    server_id: &str,
    password_authentication: bool,
    permit_root_login: &str,
    max_auth_tries: i64,
) -> Result<()> {
    mutate(
        client,
        "serverSecurity.updateSshSettings",
        json!({
            "serverId": server_id,
            "passwordAuthentication": password_authentication,
            "permitRootLogin": permit_root_login,
            "maxAuthTries": max_auth_tries,
        }),
    )
    .await
}

pub async fn remove_authorized_key(client: &Client, server_id: &str, fingerprint: &str) -> Result<()> {
    mutate(
        client,
        "serverSecurity.removeAuthorizedKey",
        json!({ "serverId": server_id, "fingerprint": fingerprint }),
    )
    .await
}

pub async fn pending_updates(client: &Client, server_id: &str) -> Result<PendingUpdates> {
    query(client, "serverSecurity.pendingUpdates", server_id).await
}

/// `banIp`: ademais de pechar a sesión, bane a IP.
pub async fn disconnect_session(client: &Client, server_id: &str, terminal: &str, ban_ip: Option<&str>) -> Result<()> {
    let mut input = json!({ "serverId": server_id, "terminal": terminal });
    if let Some(ip) = ban_ip {
        input["banIp"] = ip.into();
    }
    mutate(client, "serverSecurity.disconnectSession", input).await
}

pub async fn activity(client: &Client, server_id: &str) -> Result<ServerActivity> {
    query(client, "serverSecurity.activity", server_id).await
}
