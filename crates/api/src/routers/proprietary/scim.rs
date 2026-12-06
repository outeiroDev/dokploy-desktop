//! `apps/dokploy/server/api/routers/proprietary/scim.ts`
//!
//! `scim.generateToken` non está: chama a `auth.generateSCIMToken` de better-auth, que
//! só autentica coa cookie de sesión (ver `components/proprietary/sso/scim_dialog.rs`).

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Client, Result};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ScimProvider {
    pub id: String,
    pub provider_id: String,
    pub organization_id: Option<String>,
}

pub async fn list_providers(client: &Client) -> Result<Vec<ScimProvider>> {
    client.query("scim.listProviders").await
}

pub async fn delete_provider(client: &Client, provider_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("scim.deleteProvider", &json!({ "providerId": provider_id }))
        .await
        .map(drop)
}
