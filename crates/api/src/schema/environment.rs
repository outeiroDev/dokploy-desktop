//! `packages/server/src/db/schema/environment.ts`: a forma de `environment.one` e
//! `environment.byProjectId` (o ambiente cos seus servizos detallados).

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::Value;

use super::service::ServiceKind;

/// Servizo dun ambiente tal como o pinta a páxina do ambiente
/// (`extractServicesFromEnvironment` en Dokploy).
#[derive(Debug, Clone, PartialEq)]
pub struct EnvService {
    pub kind: ServiceKind,
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
    /// `applicationStatus` / `composeStatus` (`idle|running|done|error`).
    pub status: Option<String>,
    pub server_id: Option<String>,
    pub server_name: Option<String>,
    /// Icona propia (data URL) de aplicacións e composes.
    pub icon: Option<String>,
    /// Último despregue (`finishedAt || startedAt || createdAt` máis recente).
    pub last_deploy: Option<DateTime<Utc>>,
}

/// `{ projectId, name }` do proxecto ao que pertence o ambiente.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentProject {
    pub project_id: String,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(from = "RawEnvironmentOne")]
pub struct EnvironmentOne {
    pub environment_id: String,
    pub name: String,
    pub description: Option<String>,
    pub is_default: bool,
    pub project_id: String,
    pub env: Option<String>,
    /// Só en `environment.one`.
    pub project: Option<EnvironmentProject>,
    /// Ordenados por `createdAt` descendente, coma en Dokploy.
    pub services: Vec<EnvService>,
}

impl EnvironmentOne {
    pub fn service(&self, id: &str) -> Option<&EnvService> {
        self.services.iter().find(|s| s.id == id)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawEnvironmentOne {
    environment_id: String,
    name: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    is_default: bool,
    #[serde(default)]
    project_id: String,
    #[serde(default)]
    env: Option<String>,
    #[serde(default)]
    project: Option<EnvironmentProject>,
    #[serde(default)]
    applications: Vec<Value>,
    #[serde(default)]
    compose: Vec<Value>,
    #[serde(default)]
    libsql: Vec<Value>,
    #[serde(default)]
    mysql: Vec<Value>,
    #[serde(default)]
    redis: Vec<Value>,
    #[serde(default)]
    mongo: Vec<Value>,
    #[serde(default)]
    postgres: Vec<Value>,
    #[serde(default)]
    mariadb: Vec<Value>,
}

fn str_field(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn date_field(v: &Value, key: &str) -> Option<DateTime<Utc>> {
    v.get(key)
        .and_then(Value::as_str)
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|d| d.with_timezone(&Utc))
}

/// Data do último despregue entre `deployments` (se a API os inclúe).
fn last_deploy(v: &Value) -> Option<DateTime<Utc>> {
    v.get("deployments")?
        .as_array()?
        .iter()
        .filter_map(|d| {
            date_field(d, "finishedAt")
                .or_else(|| date_field(d, "startedAt"))
                .or_else(|| date_field(d, "createdAt"))
        })
        .max()
}

fn parse_service(kind: ServiceKind, v: &Value) -> Option<EnvService> {
    let with_icon = matches!(kind, ServiceKind::Application | ServiceKind::Compose);
    Some(EnvService {
        kind,
        id: str_field(v, kind.id_field())?,
        name: str_field(v, "name")?,
        description: str_field(v, "description"),
        created_at: date_field(v, "createdAt"),
        status: str_field(v, kind.status_field()),
        server_id: str_field(v, "serverId"),
        server_name: v.get("server").and_then(|s| str_field(s, "name")),
        icon: with_icon.then(|| str_field(v, "icon")).flatten().filter(|i| !i.is_empty()),
        last_deploy: if with_icon { last_deploy(v) } else { None },
    })
}

impl From<RawEnvironmentOne> for EnvironmentOne {
    fn from(raw: RawEnvironmentOne) -> Self {
        use ServiceKind::*;
        // A mesma orde que `allServices.push(...)` en Dokploy.
        let lists = [
            (Application, raw.applications),
            (Compose, raw.compose),
            (Libsql, raw.libsql),
            (Mysql, raw.mysql),
            (Redis, raw.redis),
            (Mongo, raw.mongo),
            (Postgres, raw.postgres),
            (Mariadb, raw.mariadb),
        ];
        let mut services: Vec<EnvService> = lists
            .into_iter()
            .flat_map(|(kind, items)| items.into_iter().filter_map(move |v| parse_service(kind, &v)))
            .collect();
        services.sort_by_key(|s| std::cmp::Reverse(s.created_at));
        Self {
            environment_id: raw.environment_id,
            name: raw.name,
            description: raw.description,
            is_default: raw.is_default,
            project_id: raw.project_id,
            env: raw.env,
            project: raw.project,
            services,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_environment_one() {
        let json = r#"{
            "name": "production", "description": "Production environment",
            "environmentId": "e1", "isDefault": true, "projectId": "p1", "env": "A=1",
            "applications": [{
                "name": "api", "applicationId": "a1", "createdAt": "2026-01-01T00:00:00.000Z",
                "applicationStatus": "done", "description": "x", "serverId": "s1",
                "icon": null, "server": {"name": "remote"},
                "deployments": [
                    {"createdAt": "2026-02-01T00:00:00.000Z"},
                    {"createdAt": "2026-01-01T00:00:00.000Z", "finishedAt": "2026-03-01T00:00:00.000Z"}
                ]
            }],
            "compose": [{
                "composeId": "c1", "name": "grafana", "createdAt": "2026-06-01T00:00:00.000Z",
                "composeStatus": "error", "description": null, "serverId": null,
                "icon": "data:image/png;base64,AAAA", "server": null
            }],
            "postgres": [{"postgresId": "pg1", "name": "db", "createdAt": "2025-01-01T00:00:00.000Z"}],
            "mariadb": [], "mongo": [], "mysql": [], "redis": [], "libsql": [],
            "project": {"projectId": "p1", "name": "Demo", "env": ""}
        }"#;
        let env: EnvironmentOne = serde_json::from_str(json).unwrap();
        assert_eq!(env.project.as_ref().unwrap().name, "Demo");
        let ids: Vec<&str> = env.services.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["c1", "a1", "pg1"]);
        let app = env.service("a1").unwrap();
        assert_eq!(app.server_name.as_deref(), Some("remote"));
        assert_eq!(app.last_deploy.unwrap().to_rfc3339(), "2026-03-01T00:00:00+00:00");
        assert_eq!(env.service("c1").unwrap().status.as_deref(), Some("error"));
        assert!(env.service("c1").unwrap().icon.is_some());
        assert_eq!(env.service("pg1").unwrap().status, None);
    }
}
