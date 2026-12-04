//! `packages/server/src/db/schema/application.ts`: o que devolve `application.one`
//! (`findApplicationById`, coas relacións `environment.project`, `server`...).
//! Só os campos que usa a páxina da aplicación; o resto ignórase.

use chrono::{DateTime, Utc};
use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Application {
    pub application_id: String,
    pub name: String,
    pub app_name: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub application_status: Option<String>,
    pub source_type: Option<String>,
    pub build_type: Option<String>,
    pub server_id: Option<String>,
    pub environment_id: String,
    pub refresh_token: Option<String>,
    pub auto_deploy: Option<bool>,
    pub clean_cache: Option<bool>,
    pub has_git_provider_access: Option<bool>,

    // Environment
    pub env: Option<String>,
    pub build_args: Option<String>,
    pub build_secrets: Option<String>,
    pub create_env_file: Option<bool>,

    // Provedores
    pub repository: Option<String>,
    pub owner: Option<String>,
    pub branch: Option<String>,
    pub build_path: Option<String>,
    pub trigger_type: Option<String>,
    pub github_id: Option<String>,
    pub gitlab_project_id: Option<i64>,
    pub gitlab_repository: Option<String>,
    pub gitlab_owner: Option<String>,
    pub gitlab_branch: Option<String>,
    pub gitlab_build_path: Option<String>,
    pub gitlab_path_namespace: Option<String>,
    pub gitlab_id: Option<String>,
    pub gitea_repository: Option<String>,
    pub gitea_owner: Option<String>,
    pub gitea_branch: Option<String>,
    pub gitea_build_path: Option<String>,
    pub gitea_id: Option<String>,
    pub bitbucket_repository: Option<String>,
    pub bitbucket_repository_slug: Option<String>,
    pub bitbucket_owner: Option<String>,
    pub bitbucket_branch: Option<String>,
    pub bitbucket_build_path: Option<String>,
    pub bitbucket_id: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub docker_image: Option<String>,
    pub registry_url: Option<String>,
    pub custom_git_url: Option<String>,
    pub custom_git_branch: Option<String>,
    pub custom_git_build_path: Option<String>,
    #[serde(rename = "customGitSSHKeyId")]
    pub custom_git_ssh_key_id: Option<String>,
    pub enable_submodules: Option<bool>,
    pub watch_paths: Option<Vec<String>>,
    pub drop_build_path: Option<String>,

    // Build type
    pub dockerfile: Option<String>,
    pub docker_context_path: Option<String>,
    pub docker_build_stage: Option<String>,
    pub heroku_version: Option<String>,
    pub railpack_version: Option<String>,
    pub publish_directory: Option<String>,
    pub is_static_spa: Option<bool>,

    // Preview deployments
    pub is_preview_deployments_active: Option<bool>,
    pub preview_env: Option<String>,
    pub preview_build_args: Option<String>,
    pub preview_build_secrets: Option<String>,
    pub preview_labels: Option<Vec<String>>,
    pub preview_wildcard: Option<String>,
    pub preview_port: Option<i64>,
    pub preview_https: Option<bool>,
    pub preview_path: Option<String>,
    pub preview_certificate_type: Option<String>,
    pub preview_custom_cert_resolver: Option<String>,
    pub preview_limit: Option<i64>,
    pub preview_require_collaborator_permissions: Option<bool>,
    pub preview_forward_auth_enabled: Option<bool>,

    // Rollbacks
    pub rollback_active: Option<bool>,
    pub rollback_registry_id: Option<String>,

    pub environment: Option<ApplicationEnvironment>,
    pub server: Option<ApplicationServer>,
}

impl Application {
    pub fn status(&self) -> &str {
        self.application_status.as_deref().unwrap_or("idle")
    }

    pub fn source_type(&self) -> &str {
        self.source_type.as_deref().unwrap_or("github")
    }

    pub fn is_dockerfile(&self) -> bool {
        self.build_type.as_deref() == Some("dockerfile")
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ApplicationEnvironment {
    pub environment_id: String,
    pub project_id: String,
    pub name: String,
    pub env: Option<String>,
    pub project: Option<ApplicationProject>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ApplicationProject {
    pub project_id: String,
    pub name: String,
    pub env: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ApplicationServer {
    pub server_id: String,
    pub name: String,
    pub ip_address: Option<String>,
    pub server_status: Option<String>,
}

/// Contas dos provedores (`github.githubProviders`, `gitlab.gitlabProviders`...).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GitProviderAccount {
    #[serde(alias = "githubId", alias = "gitlabId", alias = "bitbucketId", alias = "giteaId")]
    pub id: String,
    #[serde(alias = "githubUrl", alias = "gitlabUrl", alias = "giteaUrl")]
    pub url: Option<String>,
    pub git_provider: GitProviderName,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GitProviderName {
    pub name: String,
}

/// Repositorio dun provedor (GitHub usa `owner.login`; o resto `owner.username`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GitRepository {
    pub name: String,
    pub url: Option<String>,
    pub id: Option<i64>,
    pub slug: Option<String>,
    pub owner: GitRepositoryOwner,
}

impl GitRepository {
    pub fn owner_name(&self) -> String {
        self.owner
            .login
            .clone()
            .or_else(|| self.owner.username.clone())
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GitRepositoryOwner {
    pub login: Option<String>,
    pub username: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GitBranch {
    pub name: String,
}

/// `sshKey.allForApps`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SshKeyOption {
    pub ssh_key_id: String,
    pub name: String,
}

/// `registry.all` (só o que usa o selector de rollbacks).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RegistryOption {
    pub registry_id: String,
    pub registry_name: String,
}

/// Contedor de `docker.getContainersByAppNameMatch` / `docker.getServiceContainersByAppName`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppContainer {
    pub container_id: String,
    pub name: String,
    pub state: String,
    pub status: Option<String>,
    pub node: Option<String>,
    pub current_state: Option<String>,
    pub error: Option<String>,
}

/// `domain.one`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Domain {
    pub domain_id: String,
    pub host: String,
    pub path: Option<String>,
    pub port: Option<i64>,
    pub https: bool,
    pub certificate_type: Option<String>,
    pub custom_cert_resolver: Option<String>,
}

/// `domain.restriction`: `null` se a organización non restrinxe dominios.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DomainRestriction {
    pub patterns: Vec<String>,
    pub require_https: bool,
}

/// `previewDeployment.all` / `previewDeployment.one`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PreviewDeployment {
    pub preview_deployment_id: String,
    pub app_name: String,
    pub branch: String,
    pub pull_request_title: Option<String>,
    #[serde(rename = "pullRequestURL")]
    pub pull_request_url: Option<String>,
    pub preview_status: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
    pub application_id: String,
    pub domain: Option<Domain>,
    pub application: Option<ApplicationServerRef>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ApplicationServerRef {
    pub server_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_application_one() {
        let json = r#"{
            "applicationId": "a1", "name": "ai-back", "appName": "ai-back-x", "description": "",
            "applicationStatus": "done", "sourceType": "github", "buildType": "dockerfile",
            "environmentId": "e1", "watchPaths": [], "previewLabels": null, "previewPort": 3000,
            "customGitSSHKeyId": null, "server": null,
            "environment": { "environmentId": "e1", "projectId": "p1", "name": "production",
                "project": { "projectId": "p1", "name": "P", "env": "" } },
            "deployments": [{ "deploymentId": "d1" }]
        }"#;
        let app: Application = serde_json::from_str(json).unwrap();
        assert_eq!(app.status(), "done");
        assert!(app.is_dockerfile());
        assert_eq!(app.environment.unwrap().project.unwrap().name, "P");
    }

    #[test]
    fn parses_provider_shapes() {
        let account: GitProviderAccount = serde_json::from_str(
            r#"{"githubId":"g1","githubUrl":"https://github.com","gitProvider":{"name":"Org"}}"#,
        )
        .unwrap();
        assert_eq!(account.id, "g1");
        assert_eq!(account.git_provider.name, "Org");
        let repo: GitRepository =
            serde_json::from_str(r#"{"name":"r","url":"u","owner":{"username":"me"}}"#).unwrap();
        assert_eq!(repo.owner_name(), "me");
    }
}
