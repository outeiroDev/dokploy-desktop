//! `packages/server/src/db/schema/gitlab.ts` (o que devolve `gitlab.one`).

use serde::Deserialize;

use super::git_provider::GitProviderRow;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Gitlab {
    pub gitlab_id: String,
    pub gitlab_url: Option<String>,
    pub gitlab_internal_url: Option<String>,
    pub application_id: Option<String>,
    pub redirect_uri: Option<String>,
    pub group_name: Option<String>,
    pub git_provider_id: String,
    pub git_provider: GitProviderRow,
}
