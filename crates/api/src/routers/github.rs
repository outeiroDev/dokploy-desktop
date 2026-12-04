//! `apps/dokploy/server/api/routers/github.ts`

use serde_json::json;

use crate::schema::application::{GitBranch, GitProviderAccount, GitRepository};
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
