//! `packages/server/src/db/schema/server.ts` (só o que usa o selector de servidor).

use serde::Deserialize;

/// Elemento de `server.withSSHKey`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerOption {
    pub server_id: String,
    pub name: String,
    #[serde(default)]
    pub ip_address: String,
}
