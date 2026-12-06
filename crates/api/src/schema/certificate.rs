//! `packages/server/src/db/schema/certificate.ts`

use serde::{Deserialize, Serialize};

use crate::schema::server::ServerOption;

/// `certificates.all` (co `server` da relación) e `certificates.one`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Certificate {
    pub certificate_id: String,
    pub name: String,
    pub certificate_data: String,
    pub private_key: String,
    pub certificate_path: String,
    pub auto_renew: Option<bool>,
    pub server_id: Option<String>,
    pub server: Option<ServerOption>,
}

/// `apiCreateCertificate` (`organizationId` vai baleiro: o servidor usa o da sesión).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCertificate {
    pub name: String,
    pub certificate_data: String,
    pub private_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_id: Option<String>,
    pub organization_id: String,
}

/// `apiUpdateCertificate`
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCertificate {
    pub certificate_id: String,
    pub name: String,
    pub certificate_data: String,
    pub private_key: String,
}
