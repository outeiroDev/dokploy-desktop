//! `apps/dokploy/server/api/routers/gitea.ts`

use serde::Serialize;
use serde_json::{Value, json};

use crate::schema::application::{GitBranch, GitProviderAccount, GitRepository};
use crate::schema::gitea::Gitea;
use crate::{Client, Result};

/// `gitea.giteaProviders`
pub async fn gitea_providers(client: &Client) -> Result<Vec<GitProviderAccount>> {
    client.query("gitea.giteaProviders").await
}

/// `gitea.getGiteaRepositories`
pub async fn get_gitea_repositories(client: &Client, gitea_id: &str) -> Result<Vec<GitRepository>> {
    client.query_with("gitea.getGiteaRepositories", &json!({ "giteaId": gitea_id })).await
}

/// `gitea.getGiteaBranches`
pub async fn get_gitea_branches(client: &Client, gitea_id: &str, owner: &str, repo: &str) -> Result<Vec<GitBranch>> {
    client
        .query_with(
            "gitea.getGiteaBranches",
            &json!({ "giteaId": gitea_id, "owner": owner, "repositoryName": repo }),
        )
        .await
}

/// `gitea.getGiteaUrl`
pub async fn get_gitea_url(client: &Client, gitea_id: &str) -> Result<String> {
    client.query_with("gitea.getGiteaUrl", &json!({ "giteaId": gitea_id })).await
}

/// Input de `gitea.create` (`apiCreateGitea`, só os campos do formulario).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateGitea {
    pub client_id: String,
    pub client_secret: String,
    pub name: String,
    pub redirect_uri: String,
    pub gitea_url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gitea_internal_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub organization_name: Option<String>,
}

/// `gitea.create`: devolve `{ giteaId, clientId, giteaUrl }`.
pub async fn create(client: &Client, input: &CreateGitea) -> Result<Gitea> {
    client.mutate("gitea.create", input).await
}

/// `gitea.one`
pub async fn one(client: &Client, gitea_id: &str) -> Result<Gitea> {
    client.query_with("gitea.one", &json!({ "giteaId": gitea_id })).await
}

/// `gitea.testConnection`: "Found N repositories".
pub async fn test_connection(client: &Client, gitea_id: &str) -> Result<String> {
    client.mutate("gitea.testConnection", &json!({ "giteaId": gitea_id })).await
}

/// Input de `gitea.update` (`apiUpdateGitea`). `gitea_internal_url: None` envía `null` (borra).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGitea {
    pub gitea_id: String,
    pub git_provider_id: String,
    pub name: String,
    pub gitea_url: String,
    pub gitea_internal_url: Option<String>,
    pub client_id: String,
    pub client_secret: String,
}

/// `gitea.update`
pub async fn update(client: &Client, input: &UpdateGitea) -> Result<()> {
    client.mutate::<_, Value>("gitea.update", input).await.map(drop)
}
