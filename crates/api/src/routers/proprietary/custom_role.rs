//! `apps/dokploy/server/api/routers/proprietary/custom-role.ts`
//!
//! `create`, `update` e `remove` pasan por `requireSensitiveVerification`, que coa API key
//! sempre deixa pasar.

use serde::Serialize;
use serde_json::Value;

use crate::schema::organization::{CustomRole, Permissions, RoleMember};
use crate::{Client, Result};

pub async fn all(client: &Client) -> Result<Vec<CustomRole>> {
    client.query("customRole.all").await
}

/// `customRole.getStatements`: os recursos e as súas accións, na orde de `statements`.
pub async fn get_statements(client: &Client) -> Result<Permissions> {
    client.query("customRole.getStatements").await
}

/// `customRole.membersByRole`
pub async fn members_by_role(client: &Client, role_name: &str) -> Result<Vec<RoleMember>> {
    client.query_with("customRole.membersByRole", &[("roleName", role_name)]).await
}

/// Entrada de `customRole.create` e `customRole.update`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleInput {
    pub role_name: String,
    /// Só en `update`, cando cambia o nome.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub new_role_name: Option<String>,
    pub permissions: Permissions,
    pub allowed_domains: Vec<String>,
    pub require_https: bool,
}

/// `customRole.create` (sen `newRoleName`).
pub async fn create(client: &Client, input: &RoleInput) -> Result<()> {
    client.mutate::<_, Value>("customRole.create", input).await.map(drop)
}

/// `customRole.update`
pub async fn update(client: &Client, input: &RoleInput) -> Result<()> {
    client.mutate::<_, Value>("customRole.update", input).await.map(drop)
}

/// `customRole.remove`
pub async fn remove(client: &Client, role_name: &str) -> Result<()> {
    client
        .mutate::<_, Value>("customRole.remove", &serde_json::json!({ "roleName": role_name }))
        .await
        .map(drop)
}
