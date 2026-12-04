//! Un módulo por router de `apps/dokploy/server/api/routers/`, co mesmo nome.
//! Engade aquí os routers a medida que a UI os precise.

pub mod ai;
pub mod application;
pub mod cluster;
pub mod compose;
pub mod deployment;
pub mod docker;
pub mod docker_disk_usage;
pub mod docker_image;
pub mod docker_volume;
pub mod domain;
pub mod environment;
pub mod network;
pub mod organization;
pub mod overview;
pub mod project;
pub mod project_export_import;
pub mod proprietary;
pub mod registry;
pub mod sandbox;
pub mod schedule;
pub mod server;
pub mod settings;
pub mod swarm;
pub mod tag;
pub mod user;

use serde_json::{Map, Value};

use crate::schema::ServiceKind;
use crate::{Client, Result};

/// `<router>.deploy` para calquera tipo de servizo. Dokploy encola o despregue e responde ao momento.
pub async fn deploy(client: &Client, kind: ServiceKind, id: &str) -> Result<()> {
    let mut input = Map::new();
    input.insert(kind.id_field().into(), id.into());
    client
        .mutate::<_, Value>(&format!("{}.deploy", kind.router()), &input)
        .await
        .map(drop)
}

/// `<router>.stop` para calquera tipo de servizo (libsql non ten stop en Dokploy).
pub async fn stop(client: &Client, kind: ServiceKind, id: &str) -> Result<()> {
    let mut input = Map::new();
    input.insert(kind.id_field().into(), id.into());
    client
        .mutate::<_, Value>(&format!("{}.stop", kind.router()), &input)
        .await
        .map(drop)
}

/// Input `{ <tipo>Id: id }` común aos routers de servizo.
fn by_id(kind: ServiceKind, id: &str) -> Map<String, Value> {
    let mut input = Map::new();
    input.insert(kind.id_field().into(), id.into());
    input
}

/// `<router>.start` para calquera tipo de servizo.
pub async fn start(client: &Client, kind: ServiceKind, id: &str) -> Result<()> {
    client
        .mutate::<_, Value>(&format!("{}.start", kind.router()), &by_id(kind, id))
        .await
        .map(drop)
}

/// Borra un servizo: `application.delete` / `compose.delete` (con `deleteVolumes`)
/// e `<bd>.remove` para as bases de datos (≈ `useServiceActions`).
pub async fn remove(client: &Client, kind: ServiceKind, id: &str, delete_volumes: bool) -> Result<()> {
    let mut input = by_id(kind, id);
    let procedure = match kind {
        ServiceKind::Application => "delete",
        ServiceKind::Compose => {
            input.insert("deleteVolumes".into(), delete_volumes.into());
            "delete"
        }
        _ => "remove",
    };
    client
        .mutate::<_, Value>(&format!("{}.{procedure}", kind.router()), &input)
        .await
        .map(drop)
}

/// `<router>.move { <tipo>Id, targetEnvironmentId }`.
pub async fn move_to(client: &Client, kind: ServiceKind, id: &str, target_environment_id: &str) -> Result<()> {
    let mut input = by_id(kind, id);
    input.insert("targetEnvironmentId".into(), target_environment_id.into());
    client
        .mutate::<_, Value>(&format!("{}.move", kind.router()), &input)
        .await
        .map(drop)
}

/// `<router>.create` co input xa montado (as bases de datos teñen cada unha o seu).
pub async fn create(client: &Client, kind: ServiceKind, input: &Value) -> Result<Value> {
    client.mutate(&format!("{}.create", kind.router()), input).await
}
