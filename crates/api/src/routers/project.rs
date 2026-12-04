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
