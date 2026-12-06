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

/// Un rol de `customRole.all` (as filas de `organizationRole` co mesmo nome xa xuntas).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomRole {
    pub role: String,
    #[serde(default)]
    pub member_count: usize,
    #[serde(default)]
    pub permissions: Permissions,
    #[serde(default)]
    pub allowed_domains: Vec<String>,
    #[serde(default)]
    pub require_https: bool,
}

/// `Record<string, string[]>` (recurso → accións) gardando a orde das chaves, como
/// `Object.entries` en JS: a orde de `statements` é a da grella de permisos.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Permissions(pub Vec<(String, Vec<String>)>);

impl Permissions {
    pub fn get(&self, resource: &str) -> Option<&[String]> {
        self.0.iter().find(|(r, _)| r == resource).map(|(_, a)| a.as_slice())
    }

    pub fn has(&self, resource: &str, action: &str) -> bool {
        self.get(resource).is_some_and(|a| a.iter().any(|x| x == action))
    }

    /// `togglePermission`: quita a acción se está ou engádea ao final.
    pub fn toggle(&mut self, resource: &str, action: &str) {
        match self.0.iter_mut().find(|(r, _)| r == resource) {
            Some((_, actions)) => match actions.iter().position(|a| a == action) {
                Some(i) => {
                    actions.remove(i);
                }
                None => actions.push(action.to_string()),
            },
            None => self.0.push((resource.to_string(), vec![action.to_string()])),
        }
    }
}

impl<'de> Deserialize<'de> for Permissions {
    fn deserialize<D: serde::Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        let map = serde_json::Map::<String, serde_json::Value>::deserialize(de)?;
        Ok(Self(
            map.into_iter()
                .map(|(k, v)| (k, serde_json::from_value(v).unwrap_or_default()))
                .collect(),
        ))
    }
}

impl serde::Serialize for Permissions {
    fn serialize<S: serde::Serializer>(&self, ser: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = ser.serialize_map(Some(self.0.len()))?;
        for (k, v) in &self.0 {
            map.serialize_entry(k, v)?;
        }
        map.end()
    }
}

/// `customRole.membersByRole`
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleMember {
    pub id: String,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub first_name: Option<String>,
    #[serde(default)]
    pub last_name: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::Permissions;

    #[test]
    fn permissions_keep_order_and_toggle() {
        let mut p: Permissions = serde_json::from_str(r#"{"service":["read"],"docker":["read"],"project":[]}"#).unwrap();
        assert_eq!(p.0.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["service", "docker", "project"]);
        p.toggle("service", "create");
        p.toggle("docker", "read");
        p.toggle("logs", "read");
        assert!(p.has("service", "create") && !p.has("docker", "read") && p.has("logs", "read"));
        assert_eq!(
            serde_json::to_string(&p).unwrap(),
            r#"{"service":["read","create"],"docker":[],"project":[],"logs":["read"]}"#
        );
    }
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
