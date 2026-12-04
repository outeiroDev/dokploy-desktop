//! Un módulo por router de `apps/dokploy/server/api/routers/`, co mesmo nome.
//! Engade aquí os routers a medida que a UI os precise.

pub mod application;
pub mod cluster;
pub mod compose;
pub mod deployment;
pub mod docker;
pub mod docker_disk_usage;
pub mod docker_image;
pub mod docker_volume;
pub mod domain;
pub mod mounts;
pub mod network;
pub mod organization;
pub mod overview;
pub mod patch;
pub mod port;
pub mod project;
pub mod proprietary;
pub mod redirects;
pub mod registry;
pub mod sandbox;
pub mod schedule;
pub mod security;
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

/// `<router>.one` para calquera tipo de servizo, como JSON (cada pestana le os campos que usa).
pub async fn one(client: &Client, kind: ServiceKind, id: &str) -> Result<Value> {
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
