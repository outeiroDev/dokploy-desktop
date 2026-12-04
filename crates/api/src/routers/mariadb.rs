//! `apps/dokploy/server/api/routers/mariadb.ts`

use futures::channel::mpsc::UnboundedSender;
use serde_json::{Map, Value, json};

use crate::schema::Database;
use crate::{Client, Result};

pub async fn one(client: &Client, id: &str) -> Result<Database> {
    client.query_with("mariadb.one", &[("mariadbId", id)]).await
}

/// `mariadb.start`
pub async fn start(client: &Client, id: &str) -> Result<()> {
    mutate(client, "mariadb.start", json!({ "mariadbId": id })).await
}

/// `mariadb.stop`
pub async fn stop(client: &Client, id: &str) -> Result<()> {
    mutate(client, "mariadb.stop", json!({ "mariadbId": id })).await
}

/// `mariadb.reload` (reinicia o servizo sen reconstruílo).
pub async fn reload(client: &Client, id: &str, app_name: &str) -> Result<()> {
    mutate(client, "mariadb.reload", json!({ "mariadbId": id, "appName": app_name })).await
}

/// `mariadb.rebuild`: borra datos e volumes e volve despregar.
pub async fn rebuild(client: &Client, id: &str) -> Result<()> {
    mutate(client, "mariadb.rebuild", json!({ "mariadbId": id })).await
}

/// `mariadb.remove`: devolve o servizo borrado (co seu `environment`).
pub async fn remove(client: &Client, id: &str) -> Result<Value> {
    client.mutate("mariadb.remove", &json!({ "mariadbId": id })).await
}

/// `mariadb.update` con campos parciais (`name`, `description`, `dockerImage`, `command`, `args`...).
pub async fn update(client: &Client, id: &str, fields: Map<String, Value>) -> Result<()> {
    let mut input = fields;
    input.insert("mariadbId".into(), id.into());
    mutate(client, "mariadb.update", Value::Object(input)).await
}

/// `mariadb.saveExternalPort`
pub async fn save_external_port(client: &Client, id: &str, external_port: Option<u16>) -> Result<()> {
    mutate(client, "mariadb.saveExternalPort", json!({ "mariadbId": id, "externalPort": external_port })).await
}

/// `mariadb.changePassword`: `password_type` é `"user"` ou `"root"`.
pub async fn change_password(client: &Client, id: &str, password: &str, password_type: &str) -> Result<()> {
    let input = json!({ "mariadbId": id, "password": password, "type": password_type });
    mutate(client, "mariadb.changePassword", input).await
}

/// `mariadb.deployWithLogs` (subscription tRPC por `/drawer-logs`): envía cada liña por `tx`.
pub async fn deploy_with_logs(client: &Client, id: &str, tx: UnboundedSender<String>) -> Result<()> {
    crate::wss::drawer_logs::subscribe(client, "mariadb.deployWithLogs", &json!({ "mariadbId": id }), tx).await
}

async fn mutate(client: &Client, procedure: &str, input: Value) -> Result<()> {
    client.mutate::<_, Value>(procedure, &input).await.map(drop)
}
