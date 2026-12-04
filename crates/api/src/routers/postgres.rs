//! `apps/dokploy/server/api/routers/postgres.ts`

use futures::channel::mpsc::UnboundedSender;
use serde_json::{Map, Value, json};

use crate::schema::Database;
use crate::{Client, Result};

pub async fn one(client: &Client, id: &str) -> Result<Database> {
    client.query_with("postgres.one", &[("postgresId", id)]).await
}

/// `postgres.start`
pub async fn start(client: &Client, id: &str) -> Result<()> {
    mutate(client, "postgres.start", json!({ "postgresId": id })).await
}

/// `postgres.stop`
pub async fn stop(client: &Client, id: &str) -> Result<()> {
    mutate(client, "postgres.stop", json!({ "postgresId": id })).await
}

/// `postgres.reload` (reinicia o servizo sen reconstruílo).
pub async fn reload(client: &Client, id: &str, app_name: &str) -> Result<()> {
    mutate(client, "postgres.reload", json!({ "postgresId": id, "appName": app_name })).await
}

/// `postgres.rebuild`: borra datos e volumes e volve despregar.
pub async fn rebuild(client: &Client, id: &str) -> Result<()> {
    mutate(client, "postgres.rebuild", json!({ "postgresId": id })).await
}

/// `postgres.remove`: devolve o servizo borrado (co seu `environment`).
pub async fn remove(client: &Client, id: &str) -> Result<Value> {
    client.mutate("postgres.remove", &json!({ "postgresId": id })).await
}

/// `postgres.update` con campos parciais (`name`, `description`, `dockerImage`, `command`, `args`...).
pub async fn update(client: &Client, id: &str, fields: Map<String, Value>) -> Result<()> {
    let mut input = fields;
    input.insert("postgresId".into(), id.into());
    mutate(client, "postgres.update", Value::Object(input)).await
}

/// `postgres.saveExternalPort`
pub async fn save_external_port(client: &Client, id: &str, external_port: Option<u16>) -> Result<()> {
    mutate(client, "postgres.saveExternalPort", json!({ "postgresId": id, "externalPort": external_port })).await
}

/// `postgres.changePassword`: cambia o contrasinal no contedor e en Dokploy.
pub async fn change_password(client: &Client, id: &str, password: &str) -> Result<()> {
    mutate(client, "postgres.changePassword", json!({ "postgresId": id, "password": password })).await
}

/// `postgres.deployWithLogs` (subscription tRPC por `/drawer-logs`): envía cada liña por `tx`.
pub async fn deploy_with_logs(client: &Client, id: &str, tx: UnboundedSender<String>) -> Result<()> {
    crate::wss::drawer_logs::subscribe(client, "postgres.deployWithLogs", &json!({ "postgresId": id }), tx).await
}

async fn mutate(client: &Client, procedure: &str, input: Value) -> Result<()> {
    client.mutate::<_, Value>(procedure, &input).await.map(drop)
}
