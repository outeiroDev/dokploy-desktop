//! `apps/dokploy/server/api/routers/docker-image.ts` (router `dockerImage`)

use serde::Serialize;
use serde_json::Value;

use super::docker::ServerInput;
use crate::schema::docker::Image;
use crate::{Client, Result};

pub async fn get_images(client: &Client, server_id: Option<&str>) -> Result<Vec<Image>> {
    client.query_with("dockerImage.getImages", &ServerInput::new(server_id)).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConfigInput<'a> {
    image_ref: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    server_id: Option<&'a str>,
}

pub async fn get_image_config(client: &Client, image_ref: &str, server_id: Option<&str>) -> Result<Value> {
    client
        .query_with("dockerImage.getImageConfig", &ConfigInput { image_ref, server_id })
        .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoveInput<'a> {
    repository: &'a str,
    tag: &'a str,
    id: &'a str,
    force: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    server_id: Option<&'a str>,
}

pub async fn remove_image(
    client: &Client,
    image: &Image,
    force: bool,
    server_id: Option<&str>,
) -> Result<()> {
    let input = RemoveInput {
        repository: &image.repository,
        tag: &image.tag,
        id: &image.id,
        force,
        server_id,
    };
    client.mutate::<_, Value>("dockerImage.removeImage", &input).await.map(drop)
}
