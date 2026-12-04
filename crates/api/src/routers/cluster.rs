//! `apps/dokploy/server/api/routers/cluster.ts`

use serde::Serialize;
use serde_json::Value;

use super::docker::ServerInput;
use crate::schema::docker::ClusterNode;
use crate::{Client, Result};

pub async fn get_nodes(client: &Client, server_id: Option<&str>) -> Result<Vec<ClusterNode>> {
    client.query_with("cluster.getNodes", &ServerInput::new(server_id)).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NodeInput<'a> {
    node_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    server_id: Option<&'a str>,
}

pub async fn remove_worker(client: &Client, node_id: &str, server_id: Option<&str>) -> Result<()> {
    client
        .mutate::<_, Value>("cluster.removeWorker", &NodeInput { node_id, server_id })
        .await
        .map(drop)
}
