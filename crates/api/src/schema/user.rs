//! `packages/server/src/db/schema/user.ts` + `member` (o que devolve `user.get`).

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::Value;

/// `user.get`: o membro da organización activa, co usuario dentro.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub role: String,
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
