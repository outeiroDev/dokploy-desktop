//! `apps/dokploy/server/api/routers/swarm.ts`

use serde::Serialize;
use serde_json::Value;

use super::docker::ServerInput;
use crate::schema::docker::{ContainerStat, SwarmNode, SwarmService, SwarmTask};
use crate::{Client, Result};

pub async fn get_nodes(client: &Client, server_id: Option<&str>) -> Result<Vec<SwarmNode>> {
    client.query_with("swarm.getNodes", &ServerInput::new(server_id)).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NodeInput<'a> {
    node_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    server_id: Option<&'a str>,
}

/// `docker node inspect` completo.
pub async fn get_node_info(client: &Client, node_id: &str, server_id: Option<&str>) -> Result<Value> {
    client.query_with("swarm.getNodeInfo", &NodeInput { node_id, server_id }).await
}

pub async fn get_node_apps(client: &Client, server_id: Option<&str>) -> Result<Vec<SwarmService>> {
    client.query_with("swarm.getNodeApps", &ServerInput::new(server_id)).await
}

/// `appName` é un array: vai como parámetros repetidos (`?appName=a&appName=b`).
pub async fn get_app_infos(
    client: &Client,
    app_names: &[String],
    server_id: Option<&str>,
) -> Result<Vec<SwarmTask>> {
    let mut query: Vec<(&str, &str)> = app_names.iter().map(|n| ("appName", n.as_str())).collect();
    if let Some(server_id) = server_id {
        query.push(("serverId", server_id));
    }
    client.query_with("swarm.getAppInfos", &query).await
}

pub async fn get_container_stats(client: &Client, server_id: Option<&str>) -> Result<Vec<ContainerStat>> {
    client.query_with("swarm.getContainerStats", &ServerInput::new(server_id)).await
}
