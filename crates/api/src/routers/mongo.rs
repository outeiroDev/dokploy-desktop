//! `apps/dokploy/server/api/routers/mongo.ts`

use futures::channel::mpsc::UnboundedSender;
use serde_json::{Map, Value, json};

use crate::schema::Database;
use crate::{Client, Result};

pub async fn one(client: &Client, id: &str) -> Result<Database> {
    client.query_with("mongo.one", &[("mongoId", id)]).await
}

/// `mongo.start`
pub async fn start(client: &Client, id: &str) -> Result<()> {
    mutate(client, "mongo.start", json!({ "mongoId": id })).await
}

/// `mongo.stop`
pub async fn stop(client: &Client, id: &str) -> Result<()> {
    mutate(client, "mongo.stop", json!({ "mongoId": id })).await
}

/// `mongo.reload` (reinicia o servizo sen reconstruílo).
pub async fn reload(client: &Client, id: &str, app_name: &str) -> Result<()> {
    mutate(client, "mongo.reload", json!({ "mongoId": id, "appName": app_name })).await
}

/// `mongo.rebuild`: borra datos e volumes e volve despregar.
pub async fn rebuild(client: &Client, id: &str) -> Result<()> {
    mutate(client, "mongo.rebuild", json!({ "mongoId": id })).await
}

/// `mongo.remove`: devolve o servizo borrado (co seu `environment`).
pub async fn remove(client: &Client, id: &str) -> Result<Value> {
    client.mutate("mongo.remove", &json!({ "mongoId": id })).await
}

/// `mongo.update` con campos parciais (`name`, `description`, `dockerImage`, `command`, `args`...).
pub async fn update(client: &Client, id: &str, fields: Map<String, Value>) -> Result<()> {
    let mut input = fields;
    input.insert("mongoId".into(), id.into());
    mutate(client, "mongo.update", Value::Object(input)).await
}

/// `mongo.saveExternalPort`
pub async fn save_external_port(client: &Client, id: &str, external_port: Option<u16>) -> Result<()> {
    mutate(client, "mongo.saveExternalPort", json!({ "mongoId": id, "externalPort": external_port })).await
}

/// `mongo.changePassword`: cambia o contrasinal no contedor e en Dokploy.
pub async fn change_password(client: &Client, id: &str, password: &str) -> Result<()> {
    mutate(client, "mongo.changePassword", json!({ "mongoId": id, "password": password })).await
}

/// `mongo.deployWithLogs` (subscription tRPC por `/drawer-logs`): envía cada liña por `tx`.
pub async fn deploy_with_logs(client: &Client, id: &str, tx: UnboundedSender<String>) -> Result<()> {
    crate::wss::drawer_logs::subscribe(client, "mongo.deployWithLogs", &json!({ "mongoId": id }), tx).await
}

async fn mutate(client: &Client, procedure: &str, input: Value) -> Result<()> {
    client.mutate::<_, Value>(procedure, &input).await.map(drop)
}
