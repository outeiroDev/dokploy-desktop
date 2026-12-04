//! Os oito tipos de servizo de Dokploy (application, compose e as bases de datos).

/// Cada tipo ten o seu router tRPC e o seu campo de id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ServiceKind {
    Application,
    Compose,
    Postgres,
    Mysql,
    Mariadb,
    Mongo,
    Redis,
    Libsql,
}

impl ServiceKind {
    pub const ALL: [Self; 8] = [
        Self::Application,
        Self::Compose,
        Self::Postgres,
        Self::Mysql,
        Self::Mariadb,
        Self::Mongo,
        Self::Redis,
        Self::Libsql,
    ];

    /// Nome do router tRPC e tamén do segmento da URL (`/services/<router>/<id>`).
    pub fn router(self) -> &'static str {
        match self {
            Self::Application => "application",
            Self::Compose => "compose",
            Self::Postgres => "postgres",
            Self::Mysql => "mysql",
            Self::Mariadb => "mariadb",
            Self::Mongo => "mongo",
            Self::Redis => "redis",
            Self::Libsql => "libsql",
        }
    }

    pub fn from_router(router: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.router() == router)
    }

    pub fn id_field(self) -> &'static str {
        match self {
            Self::Application => "applicationId",
            Self::Compose => "composeId",
            Self::Postgres => "postgresId",
            Self::Mysql => "mysqlId",
            Self::Mariadb => "mariadbId",
            Self::Mongo => "mongoId",
            Self::Redis => "redisId",
            Self::Libsql => "libsqlId",
        }
    }

    pub(crate) fn status_field(self) -> &'static str {
        match self {
            Self::Compose => "composeStatus",
            _ => "applicationStatus",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Application => "Application",
            Self::Compose => "Compose",
            Self::Postgres => "Postgres",
            Self::Mysql => "MySQL",
            Self::Mariadb => "MariaDB",
            Self::Mongo => "Mongo",
            Self::Redis => "Redis",
            Self::Libsql => "libSQL",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Service {
    pub kind: ServiceKind,
    pub id: String,
    pub name: String,
    pub status: Status,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Idle,
    Running,
    Done,
    Error,
    Unknown,
}

impl From<Option<&str>> for Status {
    fn from(s: Option<&str>) -> Self {
        match s {
            Some("idle") => Self::Idle,
            Some("running") => Self::Running,
            Some("done") => Self::Done,
            Some("error") => Self::Error,
            _ => Self::Unknown,
        }
    }
}

/// Campos comúns de `<router>.one` que usan as pestanas de servizo
/// (dominios, volume backups, monitorización).
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ServiceOne {
    pub app_name: String,
    pub server_id: Option<String>,
    pub server: Option<ServiceServer>,
    /// Só compose: `"docker-compose" | "stack"`.
    pub compose_type: Option<String>,
    /// Só application: listas de acceso SSO.
    pub sso_allowed_emails: Option<Vec<String>>,
    pub sso_allowed_groups: Option<Vec<String>>,
    pub sso_allowed_email_domains: Option<Vec<String>>,
}

/// `server` dentro de `<router>.one`.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ServiceServer {
    pub ip_address: String,
    /// `metricsConfig.server.{port, token}`
    pub metrics_config: serde_json::Value,
}
