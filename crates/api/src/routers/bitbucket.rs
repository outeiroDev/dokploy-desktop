//! `apps/dokploy/server/api/routers/bitbucket.ts`

use serde_json::json;

use crate::schema::application::{GitBranch, GitProviderAccount, GitRepository};
use crate::{Client, Result};

/// `bitbucket.bitbucketProviders`
pub async fn bitbucket_providers(client: &Client) -> Result<Vec<GitProviderAccount>> {
    client.query("bitbucket.bitbucketProviders").await
}

/// `bitbucket.getBitbucketRepositories`
pub async fn get_bitbucket_repositories(client: &Client, bitbucket_id: &str) -> Result<Vec<GitRepository>> {
    client.query_with("bitbucket.getBitbucketRepositories", &json!({ "bitbucketId": bitbucket_id })).await
}

/// `bitbucket.getBitbucketBranches` (`repo`: o slug se o hai).
pub async fn get_bitbucket_branches(client: &Client, bitbucket_id: &str, owner: &str, repo: &str) -> Result<Vec<GitBranch>> {
    client
        .query_with(
            "bitbucket.getBitbucketBranches",
            &json!({ "bitbucketId": bitbucket_id, "owner": owner, "repo": repo }),
        )
        .await
}
