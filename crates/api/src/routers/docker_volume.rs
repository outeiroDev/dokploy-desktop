//! `apps/dokploy/server/api/routers/docker-volume.ts` (router `dockerVolume`)

use serde::Serialize;
use serde_json::Value;

use super::docker::ServerInput;
use crate::schema::docker::{Volume, VolumeSize};
use crate::{Client, Result};

pub async fn get_volumes(client: &Client, server_id: Option<&str>) -> Result<Vec<Volume>> {
    client.query_with("dockerVolume.getVolumes", &ServerInput::new(server_id)).await
}

pub async fn get_volumes_size(client: &Client, server_id: Option<&str>) -> Result<Vec<VolumeSize>> {
    client.query_with("dockerVolume.getVolumesSize", &ServerInput::new(server_id)).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VolumeInput<'a> {
    volume_name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    server_id: Option<&'a str>,
}

pub async fn get_volume_config(client: &Client, volume_name: &str, server_id: Option<&str>) -> Result<Value> {
    client
        .query_with("dockerVolume.getVolumeConfig", &VolumeInput { volume_name, server_id })
        .await
}

pub async fn remove_volume(client: &Client, volume_name: &str, server_id: Option<&str>) -> Result<()> {
    client
        .mutate::<_, Value>("dockerVolume.removeVolume", &VolumeInput { volume_name, server_id })
        .await
        .map(drop)
}
