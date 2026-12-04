//! `apps/dokploy/server/api/routers/network.ts`

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::docker::ServerInput;
use crate::schema::docker::Network;
use crate::{Client, Result};

pub async fn all(client: &Client, server_id: Option<&str>) -> Result<Vec<Network>> {
    client.query_with("network.all", &ServerInput::new(server_id)).await
}

/// `network.networksToSync`: redes de Dokploy que faltan en Docker.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct NetworksToSync {
    #[serde(default)]
    pub missing: Vec<MissingNetwork>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissingNetwork {
    pub network_id: String,
}

pub async fn networks_to_sync(client: &Client, server_id: Option<&str>) -> Result<NetworksToSync> {
    client.query_with("network.networksToSync", &ServerInput::new(server_id)).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ById<'a> {
    network_id: &'a str,
}

pub async fn recreate(client: &Client, network_id: &str) -> Result<()> {
    client.mutate::<_, Value>("network.recreate", &ById { network_id }).await.map(drop)
}

pub async fn remove(client: &Client, network_id: &str) -> Result<()> {
    client.mutate::<_, Value>("network.remove", &ById { network_id }).await.map(drop)
}
