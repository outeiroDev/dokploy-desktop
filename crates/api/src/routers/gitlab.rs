//! `apps/dokploy/server/api/routers/gitlab.ts`

use serde_json::json;

use crate::schema::application::{GitBranch, GitProviderAccount, GitRepository};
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
