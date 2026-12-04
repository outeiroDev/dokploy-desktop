//! `apps/dokploy/server/api/routers/compose.ts`

use serde::Serialize;
use serde_json::Value;

use crate::{Client, Result};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ById<'a> {
    compose_id: &'a str,
}

pub async fn deploy(client: &Client, compose_id: &str) -> Result<()> {
    mutate(client, "compose.deploy", compose_id).await
}

pub async fn redeploy(client: &Client, compose_id: &str) -> Result<()> {
    mutate(client, "compose.redeploy", compose_id).await
}

pub async fn start(client: &Client, compose_id: &str) -> Result<()> {
    mutate(client, "compose.start", compose_id).await
}

pub async fn cancel_deployment(client: &Client, compose_id: &str) -> Result<()> {
    mutate(client, "compose.cancelDeployment", compose_id).await
}

pub async fn stop(client: &Client, compose_id: &str) -> Result<()> {
    mutate(client, "compose.stop", compose_id).await
}

async fn mutate(client: &Client, procedure: &str, compose_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>(procedure, &ById { compose_id })
        .await
        .map(drop)
}

/// `compose.loadServices({ composeId, type })`: `type` = `"cache"` ou `"fetch"`.
pub async fn load_services(client: &Client, compose_id: &str, kind: &str) -> Result<Vec<String>> {
    client
        .query_with("compose.loadServices", &[("composeId", compose_id), ("type", kind)])
        .await
}

/// `compose.loadMountsByService`: volumes do contedor dun servizo do compose.
pub async fn load_mounts_by_service(
    client: &Client,
    compose_id: &str,
    service_name: &str,
) -> Result<Vec<crate::schema::volume_backup::NamedMount>> {
    client
        .query_with(
            "compose.loadMountsByService",
            &[("composeId", compose_id), ("serviceName", service_name)],
        )
        .await
}

/// `compose.processTemplate`: previsualiza un template en base64 sen aplicalo.
pub async fn process_template(
    client: &Client,
    compose_id: &str,
    base64: &str,
) -> Result<crate::schema::compose_template::ProcessedTemplate> {
    client
        .mutate(
            "compose.processTemplate",
            &serde_json::json!({ "composeId": compose_id, "base64": base64 }),
        )
        .await
}

/// `compose.import`: substitúe compose, variables, mounts e dominios polos do template.
pub async fn import(
    client: &Client,
    compose_id: &str,
    base64: &str,
) -> Result<crate::schema::compose_template::ImportResult> {
    let result: Option<crate::schema::compose_template::ImportResult> = client
        .mutate("compose.import", &serde_json::json!({ "composeId": compose_id, "base64": base64 }))
        .await?;
    Ok(result.unwrap_or_default())
}
