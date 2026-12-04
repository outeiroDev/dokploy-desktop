//! Un módulo por router de `apps/dokploy/server/api/routers/`, co mesmo nome.
//! Engade aquí os routers a medida que a UI os precise.

pub mod application;
pub mod bitbucket;
pub mod cluster;
pub mod compose;
pub mod deployment;
pub mod docker;
pub mod docker_disk_usage;
pub mod docker_image;
pub mod docker_volume;
pub mod domain;
pub mod gitea;
pub mod github;
pub mod gitlab;
pub mod network;
pub mod organization;
pub mod overview;
pub mod preview_deployment;
pub mod project;
pub mod proprietary;
pub mod registry;
pub mod rollback;
pub mod sandbox;
pub mod schedule;
pub mod server;
pub mod settings;
pub mod ssh_key;
pub mod swarm;
pub mod tag;
pub mod transfer;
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
