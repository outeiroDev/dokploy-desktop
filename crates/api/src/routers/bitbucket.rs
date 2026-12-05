//! `apps/dokploy/server/api/routers/bitbucket.ts`

use serde::Serialize;
use serde_json::{Value, json};

use crate::schema::application::{GitBranch, GitProviderAccount, GitRepository};
use crate::schema::bitbucket::Bitbucket;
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

/// Input de `bitbucket.create` (`apiCreateBitbucket`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateBitbucket {
    pub bitbucket_username: String,
    pub api_token: String,
    pub bitbucket_workspace_name: String,
    /// Obrigatorio no schema pero o servizo non o usa.
    pub auth_id: String,
    pub name: String,
    pub bitbucket_email: String,
}

/// `bitbucket.create`
pub async fn create(client: &Client, input: &CreateBitbucket) -> Result<()> {
    client.mutate::<_, Value>("bitbucket.create", input).await.map(drop)
}

/// `bitbucket.one`
pub async fn one(client: &Client, bitbucket_id: &str) -> Result<Bitbucket> {
    client.query_with("bitbucket.one", &json!({ "bitbucketId": bitbucket_id })).await
}

/// Input de `bitbucket.testConnection` (`apiBitbucketTestConnection`): os valores do formulario.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BitbucketTestConnection {
    pub bitbucket_id: String,
    pub bitbucket_username: String,
    pub bitbucket_email: String,
    pub workspace_name: String,
    pub api_token: String,
    pub app_password: String,
}

/// `bitbucket.testConnection`: "Found N repositories".
pub async fn test_connection(client: &Client, input: &BitbucketTestConnection) -> Result<String> {
    client.mutate("bitbucket.testConnection", input).await
}

/// Input de `bitbucket.update` (`apiUpdateBitbucket`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateBitbucket {
    pub bitbucket_id: String,
    pub git_provider_id: String,
    pub bitbucket_username: String,
    pub bitbucket_email: String,
    pub bitbucket_workspace_name: String,
    pub name: String,
    pub api_token: String,
    pub app_password: String,
}

/// `bitbucket.update`
pub async fn update(client: &Client, input: &UpdateBitbucket) -> Result<()> {
    client.mutate::<_, Value>("bitbucket.update", input).await.map(drop)
}
