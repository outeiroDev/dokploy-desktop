//! `packages/server/src/db/schema/security.ts`

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Security {
    pub security_id: String,
    pub username: String,
    pub password: String,
}

/// `apiCreateSecurity` / `apiUpdateSecurity` (con `securityId` ao actualizar).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub security_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub application_id: Option<String>,
    pub username: String,
    pub password: String,
}
