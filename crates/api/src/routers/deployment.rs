//! `apps/dokploy/server/api/routers/deployment.ts`

use crate::schema::Deployment;
use crate::schema::deployment::QueueJob;
use crate::{Client, Result};

pub async fn all_centralized(client: &Client) -> Result<Vec<Deployment>> {
    client.query("deployment.allCentralized").await
}

pub async fn queue_list(client: &Client) -> Result<Vec<QueueJob>> {
    client.query("deployment.queueList").await
}

pub async fn remove_deployment(client: &Client, deployment_id: &str) -> Result<()> {
    client
        .mutate::<_, serde_json::Value>(
            "deployment.removeDeployment",
            &serde_json::json!({ "deploymentId": deployment_id }),
        )
        .await
        .map(drop)
}

/// Logs dun despregue en vivo (`/listen-deployment`, `apps/dokploy/server/wss/listen-deployment.ts`).
pub async fn listen_socket(
    client: &Client,
    log_path: &str,
    server_id: Option<&str>,
) -> Result<crate::WebSocket> {
    let server = server_id.map(|id| format!("&serverId={id}")).unwrap_or_default();
    client
        .websocket(&format!("/listen-deployment?logPath={log_path}{server}"))
        .await
}

/// `deployment.allByType({ id, type })` (`type`: "volumeBackup", "schedule", "backup"...).
pub async fn all_by_type(
    client: &Client,
    id: &str,
    kind: &str,
) -> Result<Vec<crate::schema::schedule::ScheduleDeployment>> {
    client.query_with("deployment.allByType", &[("id", id), ("type", kind)]).await
}

pub async fn kill_process(client: &Client, deployment_id: &str) -> Result<()> {
    client
        .mutate::<_, serde_json::Value>(
            "deployment.killProcess",
            &serde_json::json!({ "deploymentId": deployment_id }),
        )
        .await
        .map(drop)
}

// --- Variantes de app-core (outra forma de resposta) ---

/// `deployment.allByType` (`type`: application, compose, previewDeployment, schedule...).
pub async fn all_by_type_core(
    client: &Client,
    id: &str,
    kind: &str,
) -> Result<Vec<crate::schema::deployment::ServiceDeployment>> {
    client
        .query_with("deployment.allByType", &[("id", id), ("type", kind)])
        .await
}
