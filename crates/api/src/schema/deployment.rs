//! `packages/server/src/db/schema/deployment.ts`, coas relacións de
//! `centralizedDeploymentsWith` (`packages/server/src/services/deployment.ts`).

use chrono::{DateTime, Utc};
use serde::Deserialize;

use super::service::Status;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Deployment {
    pub deployment_id: String,
    #[serde(default)]
    status: Option<String>,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub application_id: Option<String>,
    #[serde(default)]
    pub compose_id: Option<String>,
    #[serde(default)]
    pub build_server: Option<ServerRef>,
    #[serde(default)]
    pub application: Option<DeployedService>,
    #[serde(default)]
    pub compose: Option<DeployedService>,
    #[serde(default)]
    pub server: Option<ServerRef>,
}

impl Deployment {
    /// `d.status ?? "idle"`
    /// `d.status` tal cal (`running`, `done`, `error`, `cancelled`...).
    pub fn raw_status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    pub fn status(&self) -> Status {
        match self.status.as_deref() {
            None => Status::Idle,
            s => s.into(),
        }
    }
}

/// `application` ou `compose` dun despregue (mesmas columnas nos dous).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeployedService {
    #[serde(alias = "applicationId", alias = "composeId")]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub environment: Option<EnvironmentRef>,
    #[serde(default)]
    pub server: Option<ServerRef>,
    #[serde(default)]
    pub build_server: Option<ServerRef>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentRef {
    pub environment_id: String,
    pub name: String,
    #[serde(default)]
    pub project: Option<ProjectRef>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRef {
    pub project_id: String,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerRef {
    pub name: String,
    #[serde(default)]
    pub server_type: Option<String>,
}

/// `deployment.queueList` (`QueueJobRow` de `apps/dokploy/server/utils/deploy.ts` + `servicePath`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueJob {
    pub id: serde_json::Value,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub data: serde_json::Map<String, serde_json::Value>,
    #[serde(default)]
    pub timestamp: Option<f64>,
    #[serde(default)]
    pub processed_on: Option<f64>,
    #[serde(default)]
    pub finished_on: Option<f64>,
    #[serde(default)]
    pub failed_reason: Option<String>,
    pub state: String,
    #[serde(default)]
    pub service_path: Option<ServicePath>,
}

impl QueueJob {
    pub fn id_string(&self) -> String {
        match &self.id {
            serde_json::Value::String(s) => s.clone(),
            other => other.to_string(),
        }
    }

    pub fn data_str(&self, key: &str) -> Option<&str> {
        self.data.get(key).and_then(serde_json::Value::as_str)
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ServicePath {
    #[serde(default)]
    pub href: Option<String>,
}

/// Fila de `deployment.allByType` (despregues dun servizo, do máis novo ao máis vello).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ServiceDeployment {
    pub deployment_id: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub status: Option<String>,
    pub log_path: Option<String>,
    pub pid: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub error_message: Option<String>,
    pub build_server_id: Option<String>,
    pub rollback: Option<RollbackRef>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RollbackRef {
    pub rollback_id: String,
}
