//! `apps/dokploy/server/api/routers/environment.ts`

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::schema::environment::EnvironmentOne;
use crate::{Client, Result};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ById<'a> {
    environment_id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ByProject<'a> {
    project_id: &'a str,
}

pub async fn one(client: &Client, environment_id: &str) -> Result<EnvironmentOne> {
    client.query_with("environment.one", &ById { environment_id }).await
}

pub async fn by_project_id(client: &Client, project_id: &str) -> Result<Vec<EnvironmentOne>> {
    client
        .query_with("environment.byProjectId", &ByProject { project_id })
        .await
}

/// `apiCreateEnvironment`
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateEnvironment {
    pub project_id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

pub async fn create(client: &Client, input: &CreateEnvironment) -> Result<()> {
    client.mutate::<_, Value>("environment.create", input).await.map(drop)
}

/// `apiUpdateEnvironment`: só se envían os campos presentes.
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateEnvironment {
    pub environment_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub env: Option<String>,
}

pub async fn update(client: &Client, input: &UpdateEnvironment) -> Result<()> {
    client.mutate::<_, Value>("environment.update", input).await.map(drop)
}

pub async fn remove(client: &Client, environment_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("environment.remove", &ById { environment_id })
        .await
        .map(drop)
}

/// `apiDuplicateEnvironment`
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateEnvironment {
    pub environment_id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicatedEnvironment {
    pub environment_id: String,
}

pub async fn duplicate(client: &Client, input: &DuplicateEnvironment) -> Result<DuplicatedEnvironment> {
    client.mutate("environment.duplicate", input).await
}
