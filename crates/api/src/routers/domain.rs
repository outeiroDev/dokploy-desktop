//! `apps/dokploy/server/api/routers/domain.ts`

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::schema::domain::{Domain, DomainInput, DomainRestriction, DomainSaved, ValidateDomain};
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

pub async fn by_application_id(client: &Client, application_id: &str) -> Result<Vec<Domain>> {
    client
        .query_with("domain.byApplicationId", &[("applicationId", application_id)])
        .await
}

pub async fn by_compose_id(client: &Client, compose_id: &str) -> Result<Vec<Domain>> {
    client.query_with("domain.byComposeId", &[("composeId", compose_id)]).await
}

pub async fn one(client: &Client, domain_id: &str) -> Result<Domain> {
    client.query_with("domain.one", &ById { domain_id }).await
}

pub async fn create(client: &Client, input: &DomainInput) -> Result<DomainSaved> {
    client.mutate("domain.create", input).await
}

pub async fn update(client: &Client, input: &DomainInput) -> Result<DomainSaved> {
    client.mutate("domain.update", input).await
}

pub async fn delete(client: &Client, domain_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("domain.delete", &ById { domain_id })
        .await
        .map(drop)
}

/// `domain.generateDomain`: un host `*.sslip.io` para `app_name`.
pub async fn generate_domain(client: &Client, app_name: &str, server_id: Option<&str>) -> Result<String> {
    let mut input = json!({ "appName": app_name });
    if let Some(id) = server_id.filter(|s| !s.is_empty()) {
        input["serverId"] = id.into();
    }
    client.mutate("domain.generateDomain", &input).await
}

/// `domain.canGenerateTraefikMeDomains`: a IP do servidor (baleira se non hai).
pub async fn can_generate_traefik_me_domains(client: &Client, server_id: &str) -> Result<String> {
    client
        .query_with("domain.canGenerateTraefikMeDomains", &[("serverId", server_id)])
        .await
}

pub async fn restriction(client: &Client) -> Result<Option<DomainRestriction>> {
    client.query("domain.restriction").await
}

pub async fn validate_domain(client: &Client, domain: &str, server_id: Option<&str>) -> Result<ValidateDomain> {
    let mut input = json!({ "domain": domain });
    if let Some(id) = server_id {
        input["serverId"] = id.into();
    }
    client.mutate("domain.validateDomain", &input).await
}

// --- Variantes de app-core (outra forma de resposta) ---

/// `domain.one`
pub async fn one_core(client: &Client, domain_id: &str) -> Result<crate::schema::application::Domain> {
    client.query_with("domain.one", &ById { domain_id }).await
}

/// `domain.create`
pub async fn create_core(client: &Client, input: &serde_json::Value) -> Result<()> {
    client.mutate::<_, serde_json::Value>("domain.create", input).await.map(drop)
}

/// `domain.update`
pub async fn update_core(client: &Client, input: &serde_json::Value) -> Result<()> {
    client.mutate::<_, serde_json::Value>("domain.update", input).await.map(drop)
}

/// `domain.generateDomain`: un host `*.sslip.io` para `app_name`.
pub async fn generate_domain_core(client: &Client, app_name: &str, server_id: Option<&str>) -> Result<String> {
    client
        .mutate(
            "domain.generateDomain",
            &serde_json::json!({ "appName": app_name, "serverId": server_id.unwrap_or_default() }),
        )
        .await
}

/// `domain.restriction` (só pola ruta tRPC).
pub async fn restriction_core(client: &Client) -> Result<Option<crate::schema::application::DomainRestriction>> {
    client.trpc_query("domain.restriction", &serde_json::Value::Null).await
}
