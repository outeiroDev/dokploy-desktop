//! `apps/dokploy/server/api/routers/project-export-import.ts`

use serde::{Deserialize, Serialize};

use crate::{Client, Result};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportInput {
    pub project_id: String,
    pub service_ids: Vec<String>,
    pub passphrase: String,
}

/// Ficheiro cifrado (`.dokploy`) listo para gardar.
#[derive(Debug, Clone, Deserialize)]
pub struct ExportedBundle {
    pub filename: String,
    pub content: String,
}

pub async fn export(client: &Client, input: &ExportInput) -> Result<ExportedBundle> {
    client.mutate("projectExportImport.export", input).await
}

#[derive(Serialize)]
pub struct PreviewInput {
    pub bundle: String,
    pub passphrase: String,
}

/// `BundlePreview`
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BundlePreview {
    #[serde(default)]
    pub project_name: String,
    #[serde(default)]
    pub environments: Vec<PreviewEnvironment>,
    #[serde(default)]
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PreviewEnvironment {
    pub name: String,
    #[serde(default)]
    pub services: Vec<PreviewService>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PreviewService {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
}

pub async fn import_preview(client: &Client, input: &PreviewInput) -> Result<BundlePreview> {
    client.mutate("projectExportImport.importPreview", input).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportInput {
    pub bundle: String,
    pub passphrase: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub project_name: String,
    #[serde(default)]
    pub warnings: Vec<String>,
}

pub async fn import(client: &Client, input: &ImportInput) -> Result<ImportResult> {
    client.mutate("projectExportImport.import", input).await
}
