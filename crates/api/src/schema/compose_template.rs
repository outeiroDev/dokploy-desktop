//! Respostas de `compose.processTemplate`, `compose.previewTemplate` e `compose.import`.

use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateDomain {
    #[serde(default)]
    pub service_name: String,
    /// Número ou texto, segundo o template.
    #[serde(default)]
    pub port: Value,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub host: Option<String>,
}

impl TemplateDomain {
    /// O porto tal como o pinta Dokploy (`{domain.port}`).
    pub fn port_label(&self) -> String {
        match &self.port {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateMount {
    pub file_path: String,
    #[serde(default)]
    pub content: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct TemplateConfig {
    #[serde(default)]
    pub domains: Vec<TemplateDomain>,
    #[serde(default)]
    pub envs: Vec<String>,
    #[serde(default)]
    pub mounts: Vec<TemplateMount>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProcessedTemplate {
    #[serde(default)]
    pub compose: String,
    #[serde(default)]
    pub template: TemplateConfig,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    #[serde(default)]
    pub skipped_domains: Vec<String>,
}
