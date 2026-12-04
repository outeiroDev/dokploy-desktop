//! `packages/server/src/db/schema/redirects.ts`

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Redirect {
    pub redirect_id: String,
    pub regex: String,
    pub replacement: String,
    #[serde(default)]
    pub permanent: bool,
}

/// `apiCreateRedirect` / `apiUpdateRedirect` (con `redirectId` ao actualizar).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RedirectInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub redirect_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub application_id: Option<String>,
    pub regex: String,
    pub replacement: String,
    pub permanent: bool,
}
