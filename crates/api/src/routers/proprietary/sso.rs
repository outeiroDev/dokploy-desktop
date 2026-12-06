//! `apps/dokploy/server/api/routers/proprietary/sso.ts`
//!
//! `sso.register` e `sso.update` non están: chaman a `auth.registerSSOProvider` /
//! `auth.updateSSOProvider` de better-auth, que só autentica coa cookie de sesión.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Client, Result};

/// Columnas de `sso_provider` que devolve `listProviders`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SsoProvider {
    pub id: Option<String>,
    pub provider_id: String,
    pub issuer: String,
    pub domain: String,
    pub oidc_config: Option<String>,
    pub saml_config: Option<String>,
    pub organization_id: Option<String>,
}

pub async fn list_providers(client: &Client) -> Result<Vec<SsoProvider>> {
    client.query("sso.listProviders").await
}

pub async fn get_trusted_origins(client: &Client) -> Result<Vec<String>> {
    client.query("sso.getTrustedOrigins").await
}

pub async fn delete_provider(client: &Client, provider_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("sso.deleteProvider", &json!({ "providerId": provider_id }))
        .await
        .map(drop)
}

pub async fn add_trusted_origin(client: &Client, origin: &str) -> Result<()> {
    client
        .mutate::<_, Value>("sso.addTrustedOrigin", &json!({ "origin": origin }))
        .await
        .map(drop)
}

pub async fn remove_trusted_origin(client: &Client, origin: &str) -> Result<()> {
    client
        .mutate::<_, Value>("sso.removeTrustedOrigin", &json!({ "origin": origin }))
        .await
        .map(drop)
}

pub async fn update_trusted_origin(client: &Client, old_origin: &str, new_origin: &str) -> Result<()> {
    client
        .mutate::<_, Value>(
            "sso.updateTrustedOrigin",
            &json!({ "oldOrigin": old_origin, "newOrigin": new_origin }),
        )
        .await
        .map(drop)
}
