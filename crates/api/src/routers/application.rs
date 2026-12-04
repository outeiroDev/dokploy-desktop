//! `apps/dokploy/server/api/routers/application.ts`

use serde::Serialize;
use serde_json::Value;

use crate::{Client, Result};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ById<'a> {
    application_id: &'a str,
}

pub async fn deploy(client: &Client, application_id: &str) -> Result<()> {
    mutate(client, "application.deploy", application_id).await
}

pub async fn redeploy(client: &Client, application_id: &str) -> Result<()> {
    mutate(client, "application.redeploy", application_id).await
}

pub async fn start(client: &Client, application_id: &str) -> Result<()> {
    mutate(client, "application.start", application_id).await
}

pub async fn cancel_deployment(client: &Client, application_id: &str) -> Result<()> {
    mutate(client, "application.cancelDeployment", application_id).await
}

pub async fn stop(client: &Client, application_id: &str) -> Result<()> {
    mutate(client, "application.stop", application_id).await
}

async fn mutate(client: &Client, procedure: &str, application_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>(procedure, &ById { application_id })
        .await
        .map(drop)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MonitoringInput<'a> {
    app_name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    service_id: Option<&'a str>,
}

/// `application.readAppMonitoring`: historial gardado das stats de `app_name`
/// (`"dokploy"` = o host).
pub async fn read_app_monitoring(
    client: &Client,
    app_name: &str,
    service_id: Option<&str>,
) -> Result<crate::schema::monitoring::AppStats> {
    client
        .query_with("application.readAppMonitoring", &MonitoringInput { app_name, service_id })
        .await
}

/// `apiCreateApplication`
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateApplication {
    pub name: String,
    pub app_name: String,
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_id: Option<String>,
    pub environment_id: String,
}

pub async fn create(client: &Client, input: &CreateApplication) -> Result<()> {
    client.mutate::<_, Value>("application.create", input).await.map(drop)
}
