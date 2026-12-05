//! `apps/dokploy/server/api/routers/domain.ts`

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::schema::domain::{Domain, DomainRestriction, DomainSaved, ValidateDomain};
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

/// `domain.create`: `DomainInput` ou, para os dominios de preview, o input xa montado.
pub async fn create(client: &Client, input: &(impl Serialize + ?Sized)) -> Result<DomainSaved> {
    client.mutate("domain.create", input).await
}

/// `domain.update` (mesmo input ca `create`, co `domainId`).
pub async fn update(client: &Client, input: &(impl Serialize + ?Sized)) -> Result<DomainSaved> {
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

/// `domain.restriction`: pola ruta tRPC, que sempre a serve (non todas as versións
/// a expoñen na API REST).
pub async fn restriction(client: &Client) -> Result<Option<DomainRestriction>> {
    client.trpc_query("domain.restriction", &Value::Null).await
}

pub async fn validate_domain(client: &Client, domain: &str, server_id: Option<&str>) -> Result<ValidateDomain> {
    let mut input = json!({ "domain": domain });
    if let Some(id) = server_id {
        input["serverId"] = id.into();
    }
    client.mutate("domain.validateDomain", &input).await
}
