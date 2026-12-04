//! `apps/dokploy/server/api/routers/gitea.ts`

use serde_json::json;

use crate::schema::application::{GitBranch, GitProviderAccount, GitRepository};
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
