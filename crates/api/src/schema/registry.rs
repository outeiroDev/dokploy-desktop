//! `packages/server/src/db/schema/registry.ts` (só o que usa a UI).

use serde::{Deserialize, Serialize};

/// Fila de `registry.all` / `registry.one` (`all` non trae o `password`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Registry {
    pub registry_id: String,
    pub registry_name: String,
    #[serde(default)]
    pub image_prefix: Option<String>,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub registry_url: String,
}

/// Input de `registry.create`, `registry.update` e `registry.testRegistry`
/// (`apiCreateRegistry`, `apiUpdateRegistry`, `apiTestRegistry`).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryInput {
    /// Só en `update`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub registry_id: Option<String>,
    pub registry_name: String,
    pub username: String,
    /// En `update` sen contrasinal mantense o gardado.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    pub registry_url: String,
    /// Sempre `"cloud"`.
    pub registry_type: &'static str,
    pub image_prefix: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_id: Option<String>,
}
