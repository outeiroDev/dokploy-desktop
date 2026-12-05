//! `apps/dokploy/server/api/routers/project.ts`

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::schema::{HomeStats, Project};
use crate::{Client, Result};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ById<'a> {
    project_id: &'a str,
}

pub async fn all(client: &Client) -> Result<Vec<Project>> {
    client.query("project.all").await
}

/// `project.all` como JSON enteiro (`Project` non modela `appName` nin `serverId` dos servizos).
pub async fn all_value(client: &Client) -> Result<Vec<serde_json::Value>> {
    client.query("project.all").await
}

pub async fn one(client: &Client, project_id: &str) -> Result<Project> {
    client.query_with("project.one", &ById { project_id }).await
}

pub async fn home_stats(client: &Client) -> Result<HomeStats> {
    client.query("project.homeStats").await
}

/// `apiCreateProject`
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateProject {
    pub name: String,
    pub description: Option<String>,
}

/// Resposta de `project.create`: o proxecto e o seu ambiente por defecto.
#[derive(Debug, Clone, Deserialize)]
pub struct CreatedProject {
    pub project: IdOnly,
    pub environment: Option<EnvironmentIdOnly>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdOnly {
    pub project_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentIdOnly {
    pub environment_id: String,
}

pub async fn create(client: &Client, input: &CreateProject) -> Result<CreatedProject> {
    client.mutate("project.create", input).await
}

/// `apiUpdateProject`: só se envían os campos presentes.
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProject {
    pub project_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub env: Option<String>,
}

pub async fn update(client: &Client, input: &UpdateProject) -> Result<()> {
    client.mutate::<_, Value>("project.update", input).await.map(drop)
}

pub async fn remove(client: &Client, project_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("project.remove", &ById { project_id })
        .await
        .map(drop)
}

/// Servizo seleccionado para `project.duplicate` (`type` = router do servizo).
#[derive(Serialize)]
pub struct DuplicateService {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
}

/// Input de `project.duplicate`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateProject {
    pub source_environment_id: String,
    pub name: String,
    pub description: String,
    pub include_services: bool,
    pub selected_services: Vec<DuplicateService>,
    pub duplicate_in_same_project: bool,
}

/// Proxecto (ou ambiente) destino da copia.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicatedProject {
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub environment_id: Option<String>,
}

pub async fn duplicate(client: &Client, input: &DuplicateProject) -> Result<DuplicatedProject> {
    let value: Value = client.mutate("project.duplicate", input).await?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

/// `project.allForPermissions`: toda a árbore proxecto → ambiente → servizos (diálogo de permisos).
pub async fn all_for_permissions(client: &Client) -> Result<Vec<crate::schema::organization::ProjectForPermissions>> {
    client.query("project.allForPermissions").await
}
