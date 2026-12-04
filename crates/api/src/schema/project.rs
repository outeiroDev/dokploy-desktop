use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::Value;

use super::service::{Service, ServiceKind};
use super::tag::ProjectTag;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub project_id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub created_at: Option<DateTime<Utc>>,
    /// Variables de entorno do proxecto (`KEY=value` por liña).
    #[serde(default)]
    pub env: Option<String>,
    #[serde(default)]
    pub environments: Vec<Environment>,
    #[serde(default)]
    pub project_tags: Vec<ProjectTag>,
}

impl Project {
    /// Total de servizos en todos os ambientes.
    pub fn total_services(&self) -> usize {
        self.environments.iter().map(|e| e.services.len()).sum()
    }

    /// Ambiente por defecto ou, se non hai, o primeiro accesible.
    pub fn default_environment(&self) -> Option<&Environment> {
        self.environments
            .iter()
            .find(|e| e.is_default)
            .or(self.environments.first())
    }
}

/// Ambiente cos seus servizos xa unificados nunha soa lista.
#[derive(Debug, Clone, Deserialize)]
#[serde(from = "RawEnvironment")]
pub struct Environment {
    pub environment_id: String,
    pub name: String,
    pub is_default: bool,
    pub services: Vec<Service>,
}

/// Forma tal como a devolve `project.all`: unha lista por tipo de servizo,
/// cada unha co seu campo de id. Gardámolas como `Value` e normalizámolas.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawEnvironment {
    environment_id: String,
    name: String,
    #[serde(default)]
    is_default: bool,
    #[serde(default)]
    applications: Vec<Value>,
    #[serde(default)]
    compose: Vec<Value>,
    #[serde(default)]
    postgres: Vec<Value>,
    #[serde(default)]
    mysql: Vec<Value>,
    #[serde(default)]
    mariadb: Vec<Value>,
    #[serde(default)]
    mongo: Vec<Value>,
    #[serde(default)]
    redis: Vec<Value>,
    #[serde(default)]
    libsql: Vec<Value>,
}

impl From<RawEnvironment> for Environment {
    fn from(raw: RawEnvironment) -> Self {
        use ServiceKind::*;
        let lists = [
            (Application, raw.applications),
            (Compose, raw.compose),
            (Postgres, raw.postgres),
            (Mysql, raw.mysql),
            (Mariadb, raw.mariadb),
            (Mongo, raw.mongo),
            (Redis, raw.redis),
            (Libsql, raw.libsql),
        ];
        let services = lists
            .into_iter()
            .flat_map(|(kind, items)| {
                items.into_iter().filter_map(move |v| {
                    Some(Service {
                        kind,
                        id: v.get(kind.id_field())?.as_str()?.to_owned(),
                        name: v.get("name")?.as_str()?.to_owned(),
                        status: v.get(kind.status_field()).and_then(Value::as_str).into(),
                    })
                })
            })
            .collect();
        Self {
            environment_id: raw.environment_id,
            name: raw.name,
            is_default: raw.is_default,
            services,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::Status;

    #[test]
    fn parses_project_all() {
        let json = r#"[{
            "projectId": "p1", "name": "Demo", "description": "", "env": "",
            "environments": [{
                "name": "production", "environmentId": "e1", "isDefault": true,
                "applications": [{"applicationId": "a1", "name": "backend", "applicationStatus": "error"}],
                "compose": [{"composeId": "c1", "name": "auth", "composeStatus": "done"}],
                "postgres": [{"postgresId": "pg1", "name": "database"}],
                "redis": [], "mysql": [], "mariadb": [], "mongo": [], "libsql": []
            }],
            "projectTags": []
        }]"#;
        let projects: Vec<Project> = serde_json::from_str(json).unwrap();
        let env = &projects[0].environments[0];
        assert!(env.is_default);
        assert_eq!(env.services.len(), 3);
        assert_eq!(env.services[0].kind, ServiceKind::Application);
        assert_eq!(env.services[0].status, Status::Error);
        assert_eq!(env.services[1].id, "c1");
        assert_eq!(env.services[2].status, Status::Unknown);
    }
}
