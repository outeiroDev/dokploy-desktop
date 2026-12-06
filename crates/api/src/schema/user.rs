//! `packages/server/src/db/schema/user.ts` + `member` (o que devolve `user.get`).

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::Value;

/// `user.get`: o membro da organización activa, co usuario dentro.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    /// `member.id` (o que piden `updateMemberRole` e `removeMember`).
    #[serde(default)]
    pub id: String,
    pub role: String,
    #[serde(default)]
    pub created_at: Option<String>,
    pub user: User,
    #[serde(default)]
    pub is_instance_owner: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    #[serde(default)]
    pub first_name: Option<String>,
    #[serde(default)]
    pub last_name: Option<String>,
    pub email: String,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub allow_impersonation: bool,
    #[serde(default)]
    pub two_factor_enabled: Option<bool>,
    /// `user.all`: usuario desactivado.
    #[serde(default)]
    pub banned: Option<bool>,
    /// `user.get`: as API keys do usuario (sen o segredo).
    #[serde(default)]
    pub api_keys: Vec<ApiKey>,
    /// Facturación de Dokploy Cloud (`ShowBilling`).
    #[serde(default)]
    pub stripe_customer_id: Option<String>,
    #[serde(default)]
    pub stripe_subscription_id: Option<String>,
    #[serde(default)]
    pub servers_quantity: Option<u32>,
    #[serde(default)]
    pub send_invoice_notifications: Option<bool>,
    #[serde(default)]
    pub is_enterprise_cloud: Option<bool>,
}

/// `apikey` (as columnas que devolve `user.get`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKey {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub prefix: Option<String>,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub expires_at: Option<String>,
    pub created_at: String,
}

/// `user.createApiKey`: a key creada; `key` é o segredo e só chega esta vez.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedApiKey {
    pub id: String,
    pub key: String,
}

/// `user.one`: as capacidades e accesos dun membro (diálogo de permisos).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MemberPermissions {
    pub accessed_projects: Vec<String>,
    pub accessed_environments: Vec<String>,
    pub accessed_services: Vec<String>,
    pub accessed_git_providers: Vec<String>,
    pub accessed_servers: Vec<String>,
    pub can_create_projects: bool,
    pub can_create_services: bool,
    pub can_delete_projects: bool,
    pub can_delete_services: bool,
    pub can_delete_environments: bool,
    pub can_access_to_traefik_files: bool,
    pub can_access_to_docker: bool,
    pub can_access_to_api: bool,
    pub can_access_to_ssh_keys: bool,
    pub can_access_to_git_providers: bool,
    pub can_create_environments: bool,
}

/// `user.listSessions`: unha sesión de better-auth da organización.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRow {
    pub id: String,
    pub user_id: String,
    pub email: String,
    #[serde(default)]
    pub first_name: Option<String>,
    #[serde(default)]
    pub last_name: Option<String>,
    #[serde(default)]
    pub ip_address: Option<String>,
    #[serde(default)]
    pub user_agent: Option<String>,
    pub created_at: String,
    pub expires_at: String,
    #[serde(default)]
    pub is_current: bool,
}

/// `user.getPermissions`: `{ recurso: { acción: bool } }`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(transparent)]
pub struct Permissions(HashMap<String, Value>);

impl Permissions {
    /// Equivale a `!!permissions?.<resource>.<action>`.
    pub fn can(&self, resource: &str, action: &str) -> bool {
        self.0
            .get(resource)
            .and_then(|r| r.get(action))
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }
}
