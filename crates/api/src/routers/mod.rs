//! Un módulo por router de `apps/dokploy/server/api/routers/`, co mesmo nome.
//! Engade aquí os routers a medida que a UI os precise.

pub mod admin;
pub mod ai;
pub mod application;
pub mod backup;
pub mod bitbucket;
pub mod certificate;
pub mod cluster;
pub mod compose;
pub mod deployment;
pub mod dns_provider;
pub mod destination;
pub mod docker;
pub mod docker_disk_usage;
pub mod docker_image;
pub mod docker_volume;
pub mod domain;
pub mod environment;
pub mod git_provider;
pub mod gitea;
pub mod github;
pub mod gitlab;
pub mod libsql;
pub mod mariadb;
pub mod mongo;
pub mod mount;
pub mod mysql;
pub mod network;
pub mod notification;
pub mod organization;
pub mod overview;
pub mod patch;
pub mod port;
pub mod postgres;
pub mod preview_deployment;
pub mod project;
pub mod project_export_import;
pub mod proprietary;
pub mod redirects;
pub mod redis;
pub mod registry;
pub mod rollbacks;
pub mod sandbox;
pub mod schedule;
pub mod security;
pub mod sensitive_action;
pub mod server;
pub mod server_security;
pub mod settings;
pub mod ssh_key;
pub mod stripe;
pub mod swarm;
pub mod tag;
pub mod telemetry_provider;
pub mod transfer;
pub mod user;
pub mod vault_provider;
pub mod volume_backups;

use serde_json::{Map, Value};

use crate::schema::ServiceKind;
use crate::schema::service::ServiceOne;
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

/// `<router>.one` para calquera tipo de servizo: só os campos comúns que usan as pestanas
/// (`appName`, `serverId`, `server`...).
pub async fn one(client: &Client, kind: ServiceKind, id: &str) -> Result<ServiceOne> {
    client
        .query_with(&format!("{}.one", kind.router()), &[(kind.id_field(), id)])
        .await
}

/// O mesmo que `one`, pero como JSON enteiro (Advanced le campos distintos segundo o tipo).
pub async fn one_value(client: &Client, kind: ServiceKind, id: &str) -> Result<Value> {
    client
        .query_with(&format!("{}.one", kind.router()), &[(kind.id_field(), id)])
        .await
}

/// `<router>.update` para calquera tipo de servizo: `fields` son os campos a cambiar.
pub async fn update(client: &Client, kind: ServiceKind, id: &str, fields: Map<String, Value>) -> Result<()> {
    let mut input = fields;
    input.insert(kind.id_field().into(), id.into());
    client
        .mutate::<_, Value>(&format!("{}.update", kind.router()), &input)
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
/// Devolve o servizo borrado (co seu `environment`).
pub async fn remove(client: &Client, kind: ServiceKind, id: &str, delete_volumes: bool) -> Result<Value> {
    let mut input = by_id(kind, id);
    let procedure = match kind {
        ServiceKind::Application => "delete",
        ServiceKind::Compose => {
            input.insert("deleteVolumes".into(), delete_volumes.into());
            "delete"
        }
        _ => "remove",
    };
    client.mutate(&format!("{}.{procedure}", kind.router()), &input).await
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

/// `<router>.<procedure>({ <tipo>Id })` sen resposta (as mutations sen input propio).
async fn mutate_by_id(client: &Client, kind: ServiceKind, procedure: &str, id: &str) -> Result<()> {
    client
        .mutate::<_, Value>(&format!("{}.{procedure}", kind.router()), &by_id(kind, id))
        .await
        .map(drop)
}

/// `<router>.cancelDeployment` (application/compose).
pub async fn cancel_deployment(client: &Client, kind: ServiceKind, id: &str) -> Result<()> {
    mutate_by_id(client, kind, "cancelDeployment", id).await
}

/// `<router>.clearDeployments` (application/compose).
pub async fn clear_deployments(client: &Client, kind: ServiceKind, id: &str) -> Result<()> {
    mutate_by_id(client, kind, "clearDeployments", id).await
}

/// `<router>.killBuild` (application/compose).
pub async fn kill_build(client: &Client, kind: ServiceKind, id: &str) -> Result<()> {
    mutate_by_id(client, kind, "killBuild", id).await
}

/// `<router>.cleanQueues` (application/compose).
pub async fn clean_queues(client: &Client, kind: ServiceKind, id: &str) -> Result<()> {
    mutate_by_id(client, kind, "cleanQueues", id).await
}

/// `<router>.refreshToken` (application/compose).
pub async fn refresh_token(client: &Client, kind: ServiceKind, id: &str) -> Result<()> {
    mutate_by_id(client, kind, "refreshToken", id).await
}

/// `<router>.saveEnvironment` para calquera tipo de servizo: `fields` son `env` e os
/// campos propios do tipo (`createEnvFile` en compose, `buildArgs` en application...).
pub async fn save_environment(client: &Client, kind: ServiceKind, id: &str, fields: Map<String, Value>) -> Result<()> {
    let mut input = fields;
    input.insert(kind.id_field().into(), id.into());
    client
        .mutate::<_, Value>(&format!("{}.saveEnvironment", kind.router()), &input)
        .await
        .map(drop)
}
