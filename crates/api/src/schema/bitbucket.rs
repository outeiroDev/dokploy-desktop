//! `packages/server/src/db/schema/bitbucket.ts` (o que devolve `bitbucket.one`).

use serde::Deserialize;

use super::git_provider::GitProviderRow;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Bitbucket {
    pub bitbucket_id: String,
    pub bitbucket_username: Option<String>,
    pub bitbucket_email: Option<String>,
    /// `null` se o usuario non pode ver os segredos do provedor.
    pub app_password: Option<String>,
    pub api_token: Option<String>,
    pub bitbucket_workspace_name: Option<String>,
    pub git_provider_id: String,
    pub git_provider: GitProviderRow,
}
