//! `apps/dokploy/server/api/routers/preview-deployment.ts`

use serde_json::{Value, json};

use crate::schema::application::PreviewDeployment;
use crate::{Client, Result};

pub async fn all(client: &Client, application_id: &str) -> Result<Vec<PreviewDeployment>> {
    client
        .query_with("previewDeployment.all", &json!({ "applicationId": application_id }))
        .await
}

pub async fn one(client: &Client, preview_deployment_id: &str) -> Result<PreviewDeployment> {
    client
        .query_with("previewDeployment.one", &json!({ "previewDeploymentId": preview_deployment_id }))
        .await
}

pub async fn delete(client: &Client, preview_deployment_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("previewDeployment.delete", &json!({ "previewDeploymentId": preview_deployment_id }))
        .await
        .map(drop)
}

pub async fn redeploy(client: &Client, preview_deployment_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("previewDeployment.redeploy", &json!({ "previewDeploymentId": preview_deployment_id }))
        .await
        .map(drop)
}
