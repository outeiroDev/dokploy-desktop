//! `apps/dokploy/server/api/routers/mysql.ts`

use futures::channel::mpsc::UnboundedSender;
use serde_json::{Map, Value, json};

use crate::schema::Database;
use crate::{Client, Result};

pub async fn one(client: &Client, id: &str) -> Result<Database> {
    client.query_with("mysql.one", &[("mysqlId", id)]).await
}

/// `mysql.start`
pub async fn start(client: &Client, id: &str) -> Result<()> {
    mutate(client, "mysql.start", json!({ "mysqlId": id })).await
}

/// `mysql.stop`
pub async fn stop(client: &Client, id: &str) -> Result<()> {
    mutate(client, "mysql.stop", json!({ "mysqlId": id })).await
}

/// `mysql.reload` (reinicia o servizo sen reconstruílo).
pub async fn reload(client: &Client, id: &str, app_name: &str) -> Result<()> {
    mutate(client, "mysql.reload", json!({ "mysqlId": id, "appName": app_name })).await
}

/// `mysql.rebuild`: borra datos e volumes e volve despregar.
pub async fn rebuild(client: &Client, id: &str) -> Result<()> {
    mutate(client, "mysql.rebuild", json!({ "mysqlId": id })).await
}

/// `mysql.remove`: devolve o servizo borrado (co seu `environment`).
pub async fn remove(client: &Client, id: &str) -> Result<Value> {
    client.mutate("mysql.remove", &json!({ "mysqlId": id })).await
}

/// `mysql.update` con campos parciais (`name`, `description`, `dockerImage`, `command`, `args`...).
pub async fn update(client: &Client, id: &str, fields: Map<String, Value>) -> Result<()> {
    let mut input = fields;
    input.insert("mysqlId".into(), id.into());
    mutate(client, "mysql.update", Value::Object(input)).await
}

/// `mysql.saveExternalPort`
pub async fn save_external_port(client: &Client, id: &str, external_port: Option<u16>) -> Result<()> {
    mutate(client, "mysql.saveExternalPort", json!({ "mysqlId": id, "externalPort": external_port })).await
}

/// `mysql.changePassword`: `password_type` é `"user"` ou `"root"`.
pub async fn change_password(client: &Client, id: &str, password: &str, password_type: &str) -> Result<()> {
    let input = json!({ "mysqlId": id, "password": password, "type": password_type });
    mutate(client, "mysql.changePassword", input).await
}

/// `mysql.deployWithLogs` (subscription tRPC por `/drawer-logs`): envía cada liña por `tx`.
pub async fn deploy_with_logs(client: &Client, id: &str, tx: UnboundedSender<String>) -> Result<()> {
    crate::wss::drawer_logs::subscribe(client, "mysql.deployWithLogs", &json!({ "mysqlId": id }), tx).await
}

async fn mutate(client: &Client, procedure: &str, input: Value) -> Result<()> {
    client.mutate::<_, Value>(procedure, &input).await.map(drop)
}
