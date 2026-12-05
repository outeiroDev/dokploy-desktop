//! `packages/server/src/db/schema/github.ts` (o que devolve `github.one`).

use serde::Deserialize;

use super::git_provider::GitProviderRow;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Github {
    pub github_id: String,
    pub github_app_name: Option<String>,
    pub github_app_id: Option<i64>,
    pub github_client_id: Option<String>,
    pub github_installation_id: Option<String>,
    pub github_url: Option<String>,
    pub git_provider_id: String,
    pub git_provider: GitProviderRow,
}
