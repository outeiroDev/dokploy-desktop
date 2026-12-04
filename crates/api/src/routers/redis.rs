//! `apps/dokploy/server/api/routers/redis.ts`

use futures::channel::mpsc::UnboundedSender;
use serde_json::{Map, Value, json};

use crate::schema::Database;
use crate::{Client, Result};

pub async fn one(client: &Client, id: &str) -> Result<Database> {
    client.query_with("redis.one", &[("redisId", id)]).await
}

/// `redis.start`
pub async fn start(client: &Client, id: &str) -> Result<()> {
    mutate(client, "redis.start", json!({ "redisId": id })).await
}

/// `redis.stop`
pub async fn stop(client: &Client, id: &str) -> Result<()> {
    mutate(client, "redis.stop", json!({ "redisId": id })).await
}

/// `redis.reload` (reinicia o servizo sen reconstruílo).
pub async fn reload(client: &Client, id: &str, app_name: &str) -> Result<()> {
    mutate(client, "redis.reload", json!({ "redisId": id, "appName": app_name })).await
}

/// `redis.rebuild`: borra datos e volumes e volve despregar.
pub async fn rebuild(client: &Client, id: &str) -> Result<()> {
    mutate(client, "redis.rebuild", json!({ "redisId": id })).await
}

/// `redis.remove`: devolve o servizo borrado (co seu `environment`).
pub async fn remove(client: &Client, id: &str) -> Result<Value> {
    client.mutate("redis.remove", &json!({ "redisId": id })).await
}

/// `redis.update` con campos parciais (`name`, `description`, `dockerImage`, `command`, `args`...).
pub async fn update(client: &Client, id: &str, fields: Map<String, Value>) -> Result<()> {
    let mut input = fields;
    input.insert("redisId".into(), id.into());
    mutate(client, "redis.update", Value::Object(input)).await
}

/// `redis.saveExternalPort`
pub async fn save_external_port(client: &Client, id: &str, external_port: Option<u16>) -> Result<()> {
    mutate(client, "redis.saveExternalPort", json!({ "redisId": id, "externalPort": external_port })).await
}

/// `redis.changePassword`: cambia o contrasinal no contedor e en Dokploy.
pub async fn change_password(client: &Client, id: &str, password: &str) -> Result<()> {
    mutate(client, "redis.changePassword", json!({ "redisId": id, "password": password })).await
}

/// `redis.deployWithLogs` (subscription tRPC por `/drawer-logs`): envía cada liña por `tx`.
pub async fn deploy_with_logs(client: &Client, id: &str, tx: UnboundedSender<String>) -> Result<()> {
    crate::wss::drawer_logs::subscribe(client, "redis.deployWithLogs", &json!({ "redisId": id }), tx).await
}

async fn mutate(client: &Client, procedure: &str, input: Value) -> Result<()> {
    client.mutate::<_, Value>(procedure, &input).await.map(drop)
}
