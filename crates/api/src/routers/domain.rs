//! `apps/dokploy/server/api/routers/domain.ts`

use serde::{Deserialize, Serialize};

use crate::{Client, Result};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ById<'a> {
    domain_id: &'a str,
}

/// Resposta de `domain.toggleEnable`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ToggleEnable {
    pub enabled: bool,
    /// Os dominios de compose son labels: só se aplican no seguinte despregue.
    pub requires_redeploy: bool,
}

pub async fn toggle_enable(client: &Client, domain_id: &str) -> Result<ToggleEnable> {
    client.mutate("domain.toggleEnable", &ById { domain_id }).await
}

/// `domain.one`
pub async fn one(client: &Client, domain_id: &str) -> Result<crate::schema::application::Domain> {
    client.query_with("domain.one", &ById { domain_id }).await
}

/// `domain.create`
pub async fn create(client: &Client, input: &serde_json::Value) -> Result<()> {
    client.mutate::<_, serde_json::Value>("domain.create", input).await.map(drop)
}

/// `domain.update`
pub async fn update(client: &Client, input: &serde_json::Value) -> Result<()> {
    client.mutate::<_, serde_json::Value>("domain.update", input).await.map(drop)
}

/// `domain.generateDomain`: un host `*.sslip.io` para `app_name`.
pub async fn generate_domain(client: &Client, app_name: &str, server_id: Option<&str>) -> Result<String> {
    client
        .mutate(
            "domain.generateDomain",
            &serde_json::json!({ "appName": app_name, "serverId": server_id.unwrap_or_default() }),
        )
        .await
}

/// `domain.restriction` (só pola ruta tRPC).
pub async fn restriction(client: &Client) -> Result<Option<crate::schema::application::DomainRestriction>> {
    client.trpc_query("domain.restriction", &serde_json::Value::Null).await
}
