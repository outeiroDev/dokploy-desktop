//! `packages/server/src/db/schema/compose.ts`: o que devolve `compose.one`
//! (`findComposeById`, coas relacións `environment.project`, `server`...).
//! Só os campos que usa a páxina do compose; o resto ignórase.

use serde::{Deserialize, Serialize};

use super::application::{ApplicationEnvironment, ApplicationServer};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Compose {
    pub compose_id: String,
    pub name: String,
    pub app_name: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub compose_status: Option<String>,
    /// `"github" | "gitlab" | "bitbucket" | "gitea" | "git" | "raw"`
    pub source_type: Option<String>,
    /// `"docker-compose" | "stack"`
    pub compose_type: Option<String>,
    pub compose_file: Option<String>,
    pub compose_path: Option<String>,
    pub server_id: Option<String>,
    pub environment_id: String,
    pub refresh_token: Option<String>,
    pub auto_deploy: Option<bool>,
    pub has_git_provider_access: Option<bool>,

    // Advanced
    pub command: Option<String>,
    pub pull_images: Option<bool>,
    pub isolated_deployment: Option<bool>,
    pub service_networks: Option<Vec<ServiceNetwork>>,

    // Provedores (mesmos nomes de campo que en application)
    pub repository: Option<String>,
    pub owner: Option<String>,
    pub branch: Option<String>,
    pub trigger_type: Option<String>,
    pub github_id: Option<String>,
    pub gitlab_project_id: Option<i64>,
    pub gitlab_repository: Option<String>,
    pub gitlab_owner: Option<String>,
    pub gitlab_branch: Option<String>,
    pub gitlab_path_namespace: Option<String>,
    pub gitlab_id: Option<String>,
    pub gitea_repository: Option<String>,
    pub gitea_owner: Option<String>,
    pub gitea_branch: Option<String>,
    pub gitea_id: Option<String>,
    pub bitbucket_repository: Option<String>,
    pub bitbucket_repository_slug: Option<String>,
    pub bitbucket_owner: Option<String>,
    pub bitbucket_branch: Option<String>,
    pub bitbucket_id: Option<String>,
    pub custom_git_url: Option<String>,
    pub custom_git_branch: Option<String>,
    #[serde(rename = "customGitSSHKeyId")]
    pub custom_git_ssh_key_id: Option<String>,
    pub enable_submodules: Option<bool>,
    pub watch_paths: Option<Vec<String>>,

    pub environment: Option<ApplicationEnvironment>,
    pub server: Option<ApplicationServer>,
}

impl Compose {
    pub fn status(&self) -> &str {
        self.compose_status.as_deref().unwrap_or("idle")
    }

    /// `compose?.sourceType || "github"`
    pub fn source_type(&self) -> &str {
        self.source_type.as_deref().unwrap_or("github")
    }

    /// `data?.composeType || "docker-compose"`
    pub fn compose_type(&self) -> &str {
        match self.compose_type.as_deref() {
            Some("stack") => "stack",
            _ => "docker-compose",
        }
    }

    /// `data?.composePath` (ou o valor por defecto dos formularios).
    pub fn compose_path(&self) -> String {
        self.compose_path.clone().unwrap_or_else(|| "./docker-compose.yml".into())
    }
}

/// `serviceNetworks[]`: redes de cada servizo do compose.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ServiceNetwork {
    pub service_name: String,
    pub network_ids: Vec<String>,
    pub detach_dokploy_network: bool,
    pub attach_dokploy_network: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compose_one_shape() {
        let compose: Compose = serde_json::from_str(
            r#"{"composeId":"c1","name":"grafana","appName":"g-1","description":null,
                "composeStatus":"done","sourceType":"raw","composeType":"docker-compose",
                "composePath":"./docker-compose.yml","customGitSSHKeyId":null,
                "serviceNetworks":[{"serviceName":"web","networkIds":["n1"],"detachDokployNetwork":true,"attachDokployNetwork":false}],
                "environment":{"environmentId":"e1","projectId":"p1","name":"prod"},"server":null}"#,
        )
        .unwrap();
        assert_eq!(compose.status(), "done");
        assert_eq!(compose.source_type(), "raw");
        assert_eq!(compose.compose_type(), "docker-compose");
        assert_eq!(compose.environment.unwrap().project_id, "p1");
        let networks = compose.service_networks.unwrap();
        assert_eq!(networks[0].network_ids, vec!["n1".to_string()]);
        assert!(networks[0].detach_dokploy_network);
    }
}
