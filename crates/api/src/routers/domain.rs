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
