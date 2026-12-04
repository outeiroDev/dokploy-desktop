//! `apps/dokploy/server/api/routers/port.ts`

use serde_json::{Value, json};

use crate::schema::port::{Port, PortInput};
use crate::{Client, Result};

pub async fn create(client: &Client, input: &PortInput) -> Result<()> {
    client.mutate::<_, Value>("port.create", input).await.map(drop)
}

pub async fn one(client: &Client, port_id: &str) -> Result<Port> {
    client.query_with("port.one", &[("portId", port_id)]).await
}

pub async fn delete(client: &Client, port_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("port.delete", &json!({ "portId": port_id }))
        .await
        .map(drop)
}

pub async fn update(client: &Client, input: &PortInput) -> Result<()> {
    client.mutate::<_, Value>("port.update", input).await.map(drop)
}
