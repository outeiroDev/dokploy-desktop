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

/// `application.readTraefikConfig`: o YAML dinámico de Traefik da aplicación (`null` se non hai).
pub async fn read_traefik_config(client: &Client, application_id: &str) -> Result<Option<String>> {
    client
        .query_with("application.readTraefikConfig", &ById { application_id })
        .await
}

pub async fn update_traefik_config(client: &Client, application_id: &str, traefik_config: &str) -> Result<()> {
    client
        .mutate::<_, Value>(
            "application.updateTraefikConfig",
            &serde_json::json!({ "applicationId": application_id, "traefikConfig": traefik_config }),
        )
        .await
        .map(drop)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HighAvailabilityInput<'a> {
    application_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    workers_only: Option<bool>,
}

/// `application.highAvailabilityStatus` (`workers_only`: borrador sen gardar do interruptor).
pub async fn high_availability_status(
    client: &Client,
    application_id: &str,
    workers_only: Option<bool>,
) -> Result<crate::schema::high_availability::HighAvailabilityStatus> {
    client
        .query_with(
            "application.highAvailabilityStatus",
            &HighAvailabilityInput { application_id, workers_only },
        )
        .await
}

pub async fn high_availability_replicas(
    client: &Client,
    application_id: &str,
) -> Result<crate::schema::high_availability::HighAvailabilityReplicas> {
    client
        .query_with("application.highAvailabilityReplicas", &ById { application_id })
        .await
}

pub async fn set_high_availability(
    client: &Client,
    application_id: &str,
    enabled: bool,
    workers_only: bool,
) -> Result<()> {
    client
        .mutate::<_, Value>(
            "application.setHighAvailability",
            &serde_json::json!({ "applicationId": application_id, "enabled": enabled, "workersOnly": workers_only }),
        )
        .await
        .map(drop)
}

pub async fn rebalance_high_availability(client: &Client, application_id: &str) -> Result<()> {
    mutate(client, "application.rebalanceHighAvailability", application_id).await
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

/// `application.one`
pub async fn one(client: &Client, application_id: &str) -> Result<crate::schema::application::Application> {
    client.query_with("application.one", &ById { application_id }).await
}

/// `application.one` como JSON enteiro (para as tarxetas compartidas con compose e as bases de datos).
pub async fn one_value(client: &Client, application_id: &str) -> Result<Value> {
    client.query_with("application.one", &ById { application_id }).await
}

/// `application.update`: `input` leva `applicationId` e só os campos que cambian.
pub async fn update(client: &Client, input: &Value) -> Result<()> {
    client.mutate::<_, Value>("application.update", input).await.map(drop)
}

/// `application.reload`
pub async fn reload(client: &Client, application_id: &str, app_name: &str) -> Result<()> {
    client
        .mutate::<_, Value>(
            "application.reload",
            &serde_json::json!({ "applicationId": application_id, "appName": app_name }),
        )
        .await
        .map(drop)
}

/// `application.delete`: devolve a aplicación borrada (co `environment` para navegar).
pub async fn delete(client: &Client, application_id: &str) -> Result<Value> {
    client.mutate("application.delete", &ById { application_id }).await
}

pub async fn clear_deployments(client: &Client, application_id: &str) -> Result<()> {
    mutate(client, "application.clearDeployments", application_id).await
}

pub async fn kill_build(client: &Client, application_id: &str) -> Result<()> {
    mutate(client, "application.killBuild", application_id).await
}

pub async fn clean_queues(client: &Client, application_id: &str) -> Result<()> {
    mutate(client, "application.cleanQueues", application_id).await
}

pub async fn refresh_token(client: &Client, application_id: &str) -> Result<()> {
    mutate(client, "application.refreshToken", application_id).await
}

pub async fn disconnect_git_provider(client: &Client, application_id: &str) -> Result<()> {
    mutate(client, "application.disconnectGitProvider", application_id).await
}

/// `application.saveEnvironment`
pub async fn save_environment(client: &Client, input: &Value) -> Result<()> {
    client.mutate::<_, Value>("application.saveEnvironment", input).await.map(drop)
}

/// `application.saveBuildType`
pub async fn save_build_type(client: &Client, input: &Value) -> Result<()> {
    client.mutate::<_, Value>("application.saveBuildType", input).await.map(drop)
}

/// `application.save<Github|Gitlab|Bitbucket|Gitea|Git|Docker>Provider`
/// (`provider` = `"Github"`, `"Gitlab"`...).
pub async fn save_provider(client: &Client, provider: &str, input: &Value) -> Result<()> {
    client
        .mutate::<_, Value>(&format!("application.save{provider}Provider"), input)
        .await
        .map(drop)
}

/// `application.dropDeployment`: sobe un `.zip` e desprega (formData, pola ruta tRPC).
pub async fn drop_deployment(
    client: &Client,
    application_id: &str,
    drop_build_path: Option<&str>,
    file_name: &str,
    zip: Vec<u8>,
) -> Result<()> {
    let mut parts = vec![("applicationId", application_id)];
    if let Some(path) = drop_build_path.filter(|p| !p.is_empty()) {
        parts.push(("dropBuildPath", path));
    }
    client
        .trpc_form::<Value>("application.dropDeployment", &parts, ("zip", file_name, zip))
        .await
        .map(drop)
}
