//! apps/dokploy/server/api/routers/vault-provider.ts (router `vaultProvider`)
//!
//! `create`, `update` e `remove` levan `requireSensitiveVerification`, que coa
//! `x-api-key` sempre se permite.

use serde_json::{Map, Value, json};

use crate::schema::vault_provider::{VaultProvider, VaultProviderInput};
use crate::{Client, Result};

/// `vaultProvider.all` (config enmascarada).
pub async fn all(client: &Client) -> Result<Vec<VaultProvider>> {
    client.query("vaultProvider.all").await
}

/// `vaultProvider.one` (config enmascarada).
pub async fn one(client: &Client, vault_provider_id: &str) -> Result<VaultProvider> {
    client
        .query_with("vaultProvider.one", &[("vaultProviderId", vault_provider_id)])
        .await
}

/// `vaultProvider.create` (`vault_provider_id` vai a `None`).
pub async fn create(client: &Client, input: &VaultProviderInput) -> Result<()> {
    client.mutate::<_, Value>("vaultProvider.create", input).await.map(drop)
}

/// `vaultProvider.update`
pub async fn update(client: &Client, input: &VaultProviderInput) -> Result<()> {
    client.mutate::<_, Value>("vaultProvider.update", input).await.map(drop)
}

/// `vaultProvider.remove`
pub async fn remove(client: &Client, vault_provider_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("vaultProvider.remove", &json!({ "vaultProviderId": vault_provider_id }))
        .await
        .map(drop)
}

/// `vaultProvider.testConnection { config, vaultProviderId? }`: o servidor recupera os
/// segredos enmascarados do provedor gardado.
pub async fn test_connection(client: &Client, config: &Value, vault_provider_id: Option<&str>) -> Result<()> {
    let mut input = Map::new();
    input.insert("config".into(), config.clone());
    if let Some(id) = vault_provider_id {
        input.insert("vaultProviderId".into(), id.into());
    }
    client
        .mutate::<_, Value>("vaultProvider.testConnection", &input)
        .await
        .map(drop)
}
