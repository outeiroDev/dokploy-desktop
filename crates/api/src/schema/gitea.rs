//! `packages/server/src/db/schema/gitea.ts` (o que devolven `gitea.one` e `gitea.create`).

use serde::Deserialize;

use super::git_provider::GitProviderRow;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Gitea {
    pub gitea_id: String,
    pub gitea_url: Option<String>,
    pub gitea_internal_url: Option<String>,
    pub redirect_uri: Option<String>,
    pub client_id: Option<String>,
    /// `null` se o usuario non pode ver os segredos do provedor.
    pub client_secret: Option<String>,
    pub git_provider_id: String,
    pub git_provider: GitProviderRow,
}
