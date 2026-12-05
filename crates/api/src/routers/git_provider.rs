//! `apps/dokploy/server/api/routers/git-provider.ts`

use serde_json::{Value, json};

use crate::schema::git_provider::GitProvider;
use crate::schema::organization::GitProviderForPermissions;
use crate::{Client, Result};

/// `gitProvider.getAll`: os provedores accesibles (propios e compartidos), máis novos primeiro.
pub async fn get_all(client: &Client) -> Result<Vec<GitProvider>> {
    client.query("gitProvider.getAll").await
}

/// `gitProvider.toggleShare`: só o dono pode compartilo coa organización.
pub async fn toggle_share(client: &Client, git_provider_id: &str, shared_with_organization: bool) -> Result<()> {
    client
        .mutate::<_, Value>(
            "gitProvider.toggleShare",
            &json!({ "gitProviderId": git_provider_id, "sharedWithOrganization": shared_with_organization }),
        )
        .await
        .map(drop)
}

/// `gitProvider.allForPermissions` (precisa licenza enterprise).
pub async fn all_for_permissions(client: &Client) -> Result<Vec<GitProviderForPermissions>> {
    client.query("gitProvider.allForPermissions").await
}

/// `gitProvider.remove`
pub async fn remove(client: &Client, git_provider_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("gitProvider.remove", &json!({ "gitProviderId": git_provider_id }))
        .await
        .map(drop)
}
