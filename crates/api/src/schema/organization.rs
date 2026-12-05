//! `packages/server/src/db/schema/account.ts` (`organization`).

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Organization {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub logo: Option<String>,
    /// Rol por defecto das invitacións novas.
    #[serde(default)]
    pub default_role: Option<String>,
    #[serde(default)]
    pub require_sensitive_action_verification: bool,
    #[serde(default)]
    pub owner_id: Option<String>,
}

/// `invitation` (`organization.allInvitations`, `organization.inviteMember`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Invitation {
    pub id: String,
    pub email: String,
    pub role: String,
    pub status: String,
    pub expires_at: String,
}

/// `customRole.all` (só o nome do rol, que é o que usan os selectores de rol).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomRole {
    pub role: String,
    #[serde(default)]
    pub member_count: usize,
}

/// `project.allForPermissions` (`findOrganizationProjectTree`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectForPermissions {
    pub project_id: String,
    pub name: String,
    #[serde(default)]
    pub environments: Vec<EnvironmentForPermissions>,
}

/// Un ambiente co seus servizos, cada tipo na súa lista (`Value` para ler o id de cada táboa).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentForPermissions {
    pub environment_id: String,
    pub name: String,
    #[serde(flatten)]
    pub services: std::collections::HashMap<String, serde_json::Value>,
}

/// `server.allForPermissions`
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerForPermissions {
    pub server_id: String,
    pub name: String,
    #[serde(default)]
    pub ip_address: Option<String>,
    #[serde(default)]
    pub server_type: Option<String>,
}

/// `gitProvider.allForPermissions`
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitProviderForPermissions {
    pub git_provider_id: String,
    pub name: String,
    #[serde(default)]
    pub provider_type: Option<String>,
}
