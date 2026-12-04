//! `apps/dokploy/server/api/routers/libsql.ts`

use futures::channel::mpsc::UnboundedSender;
use serde_json::{Map, Value, json};

use crate::schema::Database;
use crate::{Client, Result};

pub async fn one(client: &Client, id: &str) -> Result<Database> {
    client.query_with("libsql.one", &[("libsqlId", id)]).await
}

/// `libsql.start`
pub async fn start(client: &Client, id: &str) -> Result<()> {
    mutate(client, "libsql.start", json!({ "libsqlId": id })).await
}

/// `libsql.stop`
pub async fn stop(client: &Client, id: &str) -> Result<()> {
    mutate(client, "libsql.stop", json!({ "libsqlId": id })).await
}

/// `libsql.reload` (reinicia o servizo sen reconstruílo).
pub async fn reload(client: &Client, id: &str, app_name: &str) -> Result<()> {
    mutate(client, "libsql.reload", json!({ "libsqlId": id, "appName": app_name })).await
}

/// `libsql.rebuild`: borra datos e volumes e volve despregar.
pub async fn rebuild(client: &Client, id: &str) -> Result<()> {
    mutate(client, "libsql.rebuild", json!({ "libsqlId": id })).await
}

/// `libsql.remove`: devolve o servizo borrado (co seu `environment`).
pub async fn remove(client: &Client, id: &str) -> Result<Value> {
    client.mutate("libsql.remove", &json!({ "libsqlId": id })).await
}

/// `libsql.update` con campos parciais (`name`, `description`, `dockerImage`, `command`, `args`...).
pub async fn update(client: &Client, id: &str, fields: Map<String, Value>) -> Result<()> {
    let mut input = fields;
    input.insert("libsqlId".into(), id.into());
    mutate(client, "libsql.update", Value::Object(input)).await
}

/// `libsql.saveExternalPorts`
pub async fn save_external_ports(
    client: &Client,
    id: &str,
    external_port: Option<u16>,
    external_grpc_port: Option<u16>,
    external_admin_port: Option<u16>,
) -> Result<()> {
    let input = json!({
        "libsqlId": id,
        "externalPort": external_port,
        "externalGRPCPort": external_grpc_port,
        "externalAdminPort": external_admin_port,
    });
    mutate(client, "libsql.saveExternalPorts", input).await
}

/// `libsql.deployWithLogs` (subscription tRPC por `/drawer-logs`): envía cada liña por `tx`.
pub async fn deploy_with_logs(client: &Client, id: &str, tx: UnboundedSender<String>) -> Result<()> {
    crate::wss::drawer_logs::subscribe(client, "libsql.deployWithLogs", &json!({ "libsqlId": id }), tx).await
}

async fn mutate(client: &Client, procedure: &str, input: Value) -> Result<()> {
    client.mutate::<_, Value>(procedure, &input).await.map(drop)
}
