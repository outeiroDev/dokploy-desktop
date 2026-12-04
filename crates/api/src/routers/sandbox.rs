//! `apps/dokploy/server/api/routers/sandbox.ts` + o WebSocket `/sandbox-exec`
//! (`apps/dokploy/server/wss/sandbox-exec.ts`).

use serde_json::{Value, json};

use crate::schema::{CreateSandbox, Sandbox, SandboxTemplate};
use crate::{Client, Result, WebSocket};

pub async fn templates(client: &Client) -> Result<Vec<SandboxTemplate>> {
    client.query("sandbox.templates").await
}

/// `sandbox.list({ serverId })`. Por GET non se pode mandar `null` (= só o servidor
/// de Dokploy), así que sen servidor pídense todos e quen chama filtra `server_id == None`.
pub async fn list(client: &Client, server_id: Option<&str>) -> Result<Vec<Sandbox>> {
    match server_id {
        Some(id) => client.query_with("sandbox.list", &[("serverId", id)]).await,
        None => client.query("sandbox.list").await,
    }
}

pub async fn one(client: &Client, sandbox_id: &str) -> Result<Sandbox> {
    client.query_with("sandbox.one", &[("sandboxId", sandbox_id)]).await
}

pub async fn create(client: &Client, input: &CreateSandbox) -> Result<Sandbox> {
    client.mutate("sandbox.create", input).await
}

pub async fn set_timeout(client: &Client, sandbox_id: &str, timeout_ms: i64) -> Result<()> {
    client
        .mutate::<_, Value>(
            "sandbox.setTimeout",
            &json!({ "sandboxId": sandbox_id, "timeoutMs": timeout_ms }),
        )
        .await
        .map(drop)
}

pub async fn kill(client: &Client, sandbox_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("sandbox.kill", &json!({ "sandboxId": sandbox_id }))
        .await
        .map(drop)
}

pub async fn remove(client: &Client, sandbox_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("sandbox.remove", &json!({ "sandboxId": sandbox_id }))
        .await
        .map(drop)
}

/// Consola: envía `{"type":"exec","cmd"}`; recibe `ready | stdout | stderr | exit | error`.
pub async fn exec_socket(client: &Client, sandbox_id: &str) -> Result<WebSocket> {
    client
        .websocket(&format!("/sandbox-exec?sandboxId={sandbox_id}"))
        .await
}
