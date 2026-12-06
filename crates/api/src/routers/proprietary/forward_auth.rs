//! `apps/dokploy/server/api/routers/proprietary/forward-auth.ts` (dominios e servidores).

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Client, Result};

/// `forwardAuth.status`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Status {
    pub enabled: bool,
}

pub async fn status(client: &Client, domain_id: &str) -> Result<Status> {
    client.query_with("forwardAuth.status", &[("domainId", domain_id)]).await
}

pub async fn enable(client: &Client, domain_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("forwardAuth.enable", &json!({ "domainId": domain_id }))
        .await
        .map(drop)
}

pub async fn disable(client: &Client, domain_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("forwardAuth.disable", &json!({ "domainId": domain_id }))
        .await
        .map(drop)
}

/// `forwardAuth.setAllowlist`: listas de acceso SSO da aplicación.
pub async fn set_allowlist(
    client: &Client,
    application_id: &str,
    emails: &[String],
    groups: &[String],
    email_domains: &[String],
) -> Result<()> {
    let input = json!({
        "applicationId": application_id,
        "emails": emails,
        "groups": groups,
        "emailDomains": email_domains,
    });
    client.mutate::<_, Value>("forwardAuth.setAllowlist", &input).await.map(drop)
}

// --- Servidores (`components/proprietary/sso/forward-auth-servers.tsx`) ---

/// Fila de `forwardAuth.serverStatus` (`getForwardAuthServerStatus`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ServerStatus {
    /// `null` = o servidor de Dokploy.
    pub server_id: Option<String>,
    pub name: String,
    pub ip_address: Option<String>,
    /// `running` | `stopped` | `unknown`
    pub status: String,
    pub auth_domain: Option<String>,
    pub https: Option<bool>,
    pub certificate_type: Option<String>,
    pub custom_cert_resolver: Option<String>,
    pub callback_url: Option<String>,
}

pub async fn server_status(client: &Client) -> Result<Vec<ServerStatus>> {
    client.query("forwardAuth.serverStatus").await
}

/// Fila de `forwardAuth.listProviders` (só os OIDC).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Provider {
    pub provider_id: String,
    pub issuer: String,
    pub domain: String,
}

pub async fn list_providers(client: &Client) -> Result<Vec<Provider>> {
    client.query("forwardAuth.listProviders").await
}

/// `apiSetForwardAuthSettings`
pub async fn set_auth_domain(
    client: &Client,
    server_id: Option<&str>,
    auth_domain: &str,
    https: bool,
    certificate_type: &str,
    custom_cert_resolver: Option<&str>,
) -> Result<()> {
    let mut input = json!({
        "serverId": server_id,
        "authDomain": auth_domain,
        "https": https,
        "certificateType": certificate_type,
    });
    if let Some(r) = custom_cert_resolver {
        input["customCertResolver"] = r.into();
    }
    client.mutate::<_, Value>("forwardAuth.setAuthDomain", &input).await.map(drop)
}

pub async fn deploy_on_server(client: &Client, server_id: Option<&str>, provider_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>(
            "forwardAuth.deployOnServer",
            &json!({ "serverId": server_id, "providerId": provider_id }),
        )
        .await
        .map(drop)
}

pub async fn remove_on_server(client: &Client, server_id: Option<&str>) -> Result<()> {
    client
        .mutate::<_, Value>("forwardAuth.removeOnServer", &json!({ "serverId": server_id }))
        .await
        .map(drop)
}

/// `forwardAuth.setPreviewEnabled` (só pola ruta tRPC).
pub async fn set_preview_enabled(client: &Client, application_id: &str, enabled: bool) -> Result<()> {
    client
        .trpc_mutate::<_, Value>(
            "forwardAuth.setPreviewEnabled",
            &json!({ "applicationId": application_id, "enabled": enabled }),
        )
        .await
        .map(drop)
}
