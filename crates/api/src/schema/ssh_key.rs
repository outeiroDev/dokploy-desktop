//! `packages/server/src/db/schema/ssh-key.ts`

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// `sshKey.all` (sen `privateKey`) e `sshKey.one` (con ela, baleira se non es owner/admin).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SshKey {
    pub ssh_key_id: String,
    pub name: String,
    pub description: Option<String>,
    pub public_key: String,
    pub private_key: String,
    pub created_at: Option<DateTime<Utc>>,
}

/// `apiCreateSshKey` (`organizationId` vai baleiro: o servidor usa o da sesión).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SshKeyInput {
    pub name: String,
    pub description: String,
    pub private_key: String,
    pub public_key: String,
    pub organization_id: String,
}

/// `sshKey.generate`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedSshKey {
    pub private_key: String,
    pub public_key: String,
}
