//! `apps/dokploy/server/api/routers/docker.ts`

use serde::Serialize;
use serde_json::Value;

use crate::schema::docker::{Container, DockerEvents, ServerHealth};
use crate::{Client, Result};

/// Input común `{ serverId?: string }` dos routers de Docker
/// (sen `serverId` = o servidor de Dokploy).
#[derive(Serialize, Default, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub struct ServerInput<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_id: Option<&'a str>,
}

impl<'a> ServerInput<'a> {
    pub fn new(server_id: Option<&'a str>) -> Self {
        Self { server_id }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ContainerInput<'a> {
    container_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    server_id: Option<&'a str>,
}

pub async fn get_containers(client: &Client, server_id: Option<&str>) -> Result<Vec<Container>> {
    client.query_with("docker.getContainers", &ServerInput::new(server_id)).await
}

pub async fn get_config(client: &Client, container_id: &str, server_id: Option<&str>) -> Result<Value> {
    client
        .query_with("docker.getConfig", &ContainerInput { container_id, server_id })
        .await
}

pub async fn remove_container(client: &Client, container_id: &str, server_id: Option<&str>) -> Result<()> {
    container_action(client, "docker.removeContainer", container_id, server_id).await
}

pub async fn restart_container(client: &Client, container_id: &str, server_id: Option<&str>) -> Result<()> {
    container_action(client, "docker.restartContainer", container_id, server_id).await
}

async fn container_action(
    client: &Client,
    procedure: &str,
    container_id: &str,
    server_id: Option<&str>,
) -> Result<()> {
    client
        .mutate::<_, Value>(procedure, &ContainerInput { container_id, server_id })
        .await
        .map(drop)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EventsInput<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    server_id: Option<&'a str>,
    minutes: u32,
}

pub async fn get_events(client: &Client, server_id: Option<&str>, minutes: u32) -> Result<DockerEvents> {
    client
        .query_with("docker.getEvents", &EventsInput { server_id, minutes })
        .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HealthInput<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    server_id: Option<&'a str>,
    since_hours: u32,
}

pub async fn get_server_health(
    client: &Client,
    server_id: Option<&str>,
    since_hours: u32,
) -> Result<ServerHealth> {
    client
        .query_with("docker.getServerHealth", &HealthInput { server_id, since_hours })
        .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppNameMatchInput<'a> {
    app_name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    app_type: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    server_id: Option<&'a str>,
}

/// `docker.getContainersByAppNameMatch`: contedores dun compose/stack.
pub async fn get_containers_by_app_name_match(
    client: &Client,
    app_name: &str,
    app_type: Option<&str>,
    server_id: Option<&str>,
) -> Result<Vec<crate::schema::docker::AppContainer>> {
    client
        .query_with(
            "docker.getContainersByAppNameMatch",
            &AppNameMatchInput { app_name, app_type, server_id },
        )
        .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppNameInput<'a> {
    app_name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    server_id: Option<&'a str>,
}

/// `docker.getServiceContainersByAppName` (modo "Swarm": tarefas do servizo).
pub async fn get_service_containers_by_app_name(
    client: &Client,
    app_name: &str,
    server_id: Option<&str>,
) -> Result<Vec<crate::schema::application::AppContainer>> {
    client
        .query_with("docker.getServiceContainersByAppName", &AppNameInput { app_name, server_id })
        .await
}

// --- Variantes de app-core (outra forma de resposta) ---

/// `docker.getContainersByAppNameMatch` (modo "Native").
pub async fn get_containers_by_app_name_match_core(
    client: &Client,
    app_name: &str,
    server_id: Option<&str>,
) -> Result<Vec<crate::schema::application::AppContainer>> {
    client
        .query_with("docker.getContainersByAppNameMatch", &AppNameInput { app_name, server_id })
        .await
}

// --- Accións de contedor da pestana "Containers" do compose ---

pub async fn start_container(client: &Client, container_id: &str, server_id: Option<&str>) -> Result<()> {
    container_action(client, "docker.startContainer", container_id, server_id).await
}

pub async fn stop_container(client: &Client, container_id: &str, server_id: Option<&str>) -> Result<()> {
    container_action(client, "docker.stopContainer", container_id, server_id).await
}

pub async fn kill_container(client: &Client, container_id: &str, server_id: Option<&str>) -> Result<()> {
    container_action(client, "docker.killContainer", container_id, server_id).await
}

/// `docker.getContainersByAppNameMatch` co `appType` (o compose distingue `stack`):
/// contedores con `node`, como os de `getServiceContainersByAppName`.
pub async fn get_compose_containers(
    client: &Client,
    app_name: &str,
    app_type: &str,
    server_id: Option<&str>,
) -> Result<Vec<crate::schema::application::AppContainer>> {
    client
        .query_with(
            "docker.getContainersByAppNameMatch",
            &AppNameMatchInput { app_name, app_type: Some(app_type), server_id },
        )
        .await
}

/// `docker.getStackContainersByAppName` (modo "Swarm" dos logs dun stack).
pub async fn get_stack_containers_by_app_name(
    client: &Client,
    app_name: &str,
    server_id: Option<&str>,
) -> Result<Vec<crate::schema::application::AppContainer>> {
    client
        .query_with("docker.getStackContainersByAppName", &AppNameInput { app_name, server_id })
        .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppLabelInput<'a> {
    app_name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    server_id: Option<&'a str>,
    /// `standalone` | `swarm`
    r#type: &'a str,
}

/// `docker.getContainersByAppLabel` (`ShowModalLogs` do servidor web: `dokploy`, `dokploy-traefik`).
pub async fn get_containers_by_app_label(
    client: &Client,
    app_name: &str,
    server_id: Option<&str>,
    r#type: &str,
) -> Result<Vec<crate::schema::application::AppContainer>> {
    client
        .query_with("docker.getContainersByAppLabel", &AppLabelInput { app_name, server_id, r#type })
        .await
}
