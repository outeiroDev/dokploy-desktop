//! `packages/server/src/db/schema/vault-provider.ts`

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// `vaultProviderAssignmentSchema`: sen `environmentIds` vale para todos os ambientes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VaultProviderAssignment {
    pub project_id: String,
    pub environment_ids: Vec<String>,
}

/// `vaultProvider.all` / `vaultProvider.one`: `config` chega cos segredos enmascarados
/// (`maskVaultProviderConfig` → `"********"`). Gárdase como mapa porque cada
/// `providerType` ten os seus campos (`vaultProviderConfigSchema`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VaultProvider {
    pub vault_provider_id: String,
    pub name: String,
    pub provider_type: String,
    pub config: Map<String, Value>,
    pub assignments: Vec<VaultProviderAssignment>,
    pub created_at: Option<String>,
}

/// `apiCreateVaultProvider` / `apiUpdateVaultProvider` (con `vaultProviderId`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultProviderInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vault_provider_id: Option<String>,
    pub name: String,
    pub config: Value,
    pub assignments: Vec<VaultProviderAssignment>,
}
