//! `apps/dokploy/server/api/routers/gitlab.ts`

use serde::Serialize;
use serde_json::{Value, json};

use crate::schema::application::{GitBranch, GitProviderAccount, GitRepository};
use crate::schema::gitlab::Gitlab;
use crate::{Client, Result};

/// `gitlab.gitlabProviders`
pub async fn gitlab_providers(client: &Client) -> Result<Vec<GitProviderAccount>> {
    client.query("gitlab.gitlabProviders").await
}

/// `gitlab.getGitlabRepositories`
pub async fn get_gitlab_repositories(client: &Client, gitlab_id: &str) -> Result<Vec<GitRepository>> {
    client.query_with("gitlab.getGitlabRepositories", &json!({ "gitlabId": gitlab_id })).await
}

/// `gitlab.getGitlabBranches` (`id`: id do proxecto en GitLab).
pub async fn get_gitlab_branches(
    client: &Client,
    gitlab_id: &str,
    owner: &str,
    repo: &str,
    id: i64,
) -> Result<Vec<GitBranch>> {
    client
        .query_with(
            "gitlab.getGitlabBranches",
            &json!({ "gitlabId": gitlab_id, "owner": owner, "repo": repo, "id": id }),
        )
        .await
}

/// Input de `gitlab.create` (`apiCreateGitlab`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateGitlab {
    pub application_id: String,
    pub secret: String,
    pub group_name: String,
    /// Obrigatorio no schema pero o servizo non o usa.
    pub auth_id: String,
    pub name: String,
    pub redirect_uri: String,
    pub gitlab_url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gitlab_internal_url: Option<String>,
}

/// `gitlab.create`
pub async fn create(client: &Client, input: &CreateGitlab) -> Result<()> {
    client.mutate::<_, Value>("gitlab.create", input).await.map(drop)
}

/// `gitlab.one`
pub async fn one(client: &Client, gitlab_id: &str) -> Result<Gitlab> {
    client.query_with("gitlab.one", &json!({ "gitlabId": gitlab_id })).await
}

/// `gitlab.testConnection`: "Found N repositories".
pub async fn test_connection(client: &Client, gitlab_id: &str, group_name: &str) -> Result<String> {
    client
        .mutate("gitlab.testConnection", &json!({ "gitlabId": gitlab_id, "groupName": group_name }))
        .await
}

/// Input de `gitlab.update` (`apiUpdateGitlab`). `gitlab_internal_url: None` envía `null` (borra).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGitlab {
    pub gitlab_id: String,
    pub git_provider_id: String,
    pub group_name: String,
    pub name: String,
    pub gitlab_url: String,
    pub gitlab_internal_url: Option<String>,
}

/// `gitlab.update`
pub async fn update(client: &Client, input: &UpdateGitlab) -> Result<()> {
    client.mutate::<_, Value>("gitlab.update", input).await.map(drop)
}
