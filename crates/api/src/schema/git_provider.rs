//! `packages/server/src/db/schema/git-provider.ts` (+ o que devolve `gitProvider.getAll`).

use serde::Deserialize;

/// Fila de `git_provider` tal como vai aniñada en `<provedor>.one` (`gitProvider`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GitProviderRow {
    pub git_provider_id: String,
    pub name: String,
    /// `github` | `gitlab` | `bitbucket` | `gitea`
    pub provider_type: String,
    pub created_at: String,
    pub organization_id: String,
    pub user_id: String,
    pub shared_with_organization: bool,
}

/// Elemento de `gitProvider.getAll`: a fila, `isOwner` e un resumo de cada provedor
/// (só un deles vén cuberto, segundo `providerType`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GitProvider {
    pub git_provider_id: String,
    pub name: String,
    pub provider_type: String,
    pub created_at: String,
    pub organization_id: String,
    pub user_id: String,
    pub shared_with_organization: bool,
    pub is_owner: bool,
    pub github: Option<GithubSummary>,
    pub gitlab: Option<GitlabSummary>,
    pub bitbucket: Option<BitbucketSummary>,
    pub gitea: Option<GiteaSummary>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GithubSummary {
    pub github_id: String,
    /// URL da app en GitHub (`html_url`, p.ex. `https://github.com/apps/x`).
    pub github_app_name: Option<String>,
    pub github_app_id: Option<i64>,
    pub github_installation_id: Option<String>,
    pub github_url: Option<String>,
    pub is_configured: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GitlabSummary {
    pub gitlab_id: String,
    pub application_id: Option<String>,
    pub gitlab_url: Option<String>,
    pub is_configured: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BitbucketSummary {
    pub bitbucket_id: String,
    pub bitbucket_username: Option<String>,
    pub is_configured: bool,
    /// Usa App Password e non API Token.
    pub is_deprecated: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GiteaSummary {
    pub gitea_id: String,
    pub gitea_url: Option<String>,
    pub client_id: Option<String>,
    pub is_configured: bool,
}

/// Elemento de `gitProvider.allForPermissions`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GitProviderOption {
    pub git_provider_id: String,
    pub name: String,
    pub provider_type: String,
}

#[cfg(test)]
mod tests {
    use super::GitProvider;

    #[test]
    fn parses_get_all_item() {
        let p: GitProvider = serde_json::from_str(
            r#"{"gitProviderId":"p1","name":"Org","providerType":"github","createdAt":"2025-09-08T10:49:51.399Z",
                "organizationId":"o","userId":"u","sharedWithOrganization":true,"gitlab":null,"bitbucket":null,
                "github":{"githubId":"g1","githubAppName":"https://github.com/apps/x","githubAppId":1,
                "githubInstallationId":"2","githubUrl":"https://github.com","isConfigured":true},
                "gitea":null,"isOwner":true}"#,
        )
        .unwrap();
        assert!(p.is_owner && p.shared_with_organization);
        let gh = p.github.unwrap();
        assert_eq!(gh.github_id, "g1");
        assert!(gh.is_configured);
        assert!(p.gitlab.is_none());
    }
}
