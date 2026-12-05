//! `packages/server/src/db/schema/destination.ts` (só o que usa a UI).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Destination {
    #[serde(default)]
    pub destination_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub encryption_enabled: bool,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub access_key: String,
    #[serde(default)]
    pub secret_access_key: String,
    #[serde(default)]
    pub bucket: String,
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub endpoint: String,
    #[serde(default)]
    pub additional_flags: Option<Vec<String>>,
    /// `null` sen clave; `""` se está cifrada no servidor (`withReadableKey`).
    #[serde(default)]
    pub encryption_key: Option<String>,
    #[serde(default)]
    pub created_at: String,
}

/// Input de `destination.create`, `destination.update` e `destination.testConnection`
/// (`apiCreateDestination`, `apiUpdateDestination`).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DestinationInput {
    /// Só en `update`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destination_id: Option<String>,
    pub name: String,
    pub provider: String,
    pub access_key: String,
    pub secret_access_key: String,
    pub bucket: String,
    pub region: String,
    pub endpoint: String,
    pub additional_flags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encryption_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encryption_key: Option<String>,
}
