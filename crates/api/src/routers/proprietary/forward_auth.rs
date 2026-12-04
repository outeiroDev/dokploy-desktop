//! `apps/dokploy/server/api/routers/proprietary/forward-auth.ts` (só o que usan os dominios).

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
