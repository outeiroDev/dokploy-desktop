//! `apps/dokploy/server/api/routers/github.ts`

use serde::Serialize;
use serde_json::{Value, json};

use crate::schema::application::{GitBranch, GitProviderAccount, GitRepository};
use crate::schema::github::Github;
use crate::{Client, Result};

/// `github.githubProviders`
pub async fn github_providers(client: &Client) -> Result<Vec<GitProviderAccount>> {
    client.query("github.githubProviders").await
}

/// `github.getGithubRepositories`
pub async fn get_github_repositories(client: &Client, github_id: &str) -> Result<Vec<GitRepository>> {
    client.query_with("github.getGithubRepositories", &json!({ "githubId": github_id })).await
}

/// `github.getGithubBranches`
pub async fn get_github_branches(client: &Client, github_id: &str, owner: &str, repo: &str) -> Result<Vec<GitBranch>> {
    client
        .query_with("github.getGithubBranches", &json!({ "githubId": github_id, "owner": owner, "repo": repo }))
        .await
}

/// `github.one`
pub async fn one(client: &Client, github_id: &str) -> Result<Github> {
    client.query_with("github.one", &json!({ "githubId": github_id })).await
}

/// `github.testConnection`: "Found N repositories".
pub async fn test_connection(client: &Client, github_id: &str) -> Result<String> {
    client.mutate("github.testConnection", &json!({ "githubId": github_id })).await
}

/// Input de `github.update` (`apiUpdateGithub`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGithub {
    pub github_id: String,
    pub name: String,
    pub git_provider_id: String,
    pub github_app_name: String,
}

/// `github.update`
pub async fn update(client: &Client, input: &UpdateGithub) -> Result<()> {
    client.mutate::<_, Value>("github.update", input).await.map(drop)
}
