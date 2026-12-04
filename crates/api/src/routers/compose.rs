//! `apps/dokploy/server/api/routers/compose.ts`

use serde::Serialize;
use serde_json::Value;

use crate::{Client, Result};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ById<'a> {
    compose_id: &'a str,
}

pub async fn deploy(client: &Client, compose_id: &str) -> Result<()> {
    mutate(client, "compose.deploy", compose_id).await
}

pub async fn redeploy(client: &Client, compose_id: &str) -> Result<()> {
    mutate(client, "compose.redeploy", compose_id).await
}

pub async fn start(client: &Client, compose_id: &str) -> Result<()> {
    mutate(client, "compose.start", compose_id).await
}

pub async fn cancel_deployment(client: &Client, compose_id: &str) -> Result<()> {
    mutate(client, "compose.cancelDeployment", compose_id).await
}

pub async fn stop(client: &Client, compose_id: &str) -> Result<()> {
    mutate(client, "compose.stop", compose_id).await
}

async fn mutate(client: &Client, procedure: &str, compose_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>(procedure, &ById { compose_id })
        .await
        .map(drop)
}

/// `compose.loadServices({ composeId, type })`: `type` = `"cache"` ou `"fetch"`.
pub async fn load_services(client: &Client, compose_id: &str, kind: &str) -> Result<Vec<String>> {
    client
        .query_with("compose.loadServices", &[("composeId", compose_id), ("type", kind)])
        .await
}

/// `compose.loadMountsByService`: volumes do contedor dun servizo do compose.
pub async fn load_mounts_by_service(
    client: &Client,
    compose_id: &str,
    service_name: &str,
) -> Result<Vec<crate::schema::volume_backup::NamedMount>> {
    client
        .query_with(
            "compose.loadMountsByService",
            &[("composeId", compose_id), ("serviceName", service_name)],
        )
        .await
}

/// `compose.processTemplate`: previsualiza un template en base64 sen aplicalo.
pub async fn process_template(
    client: &Client,
    compose_id: &str,
    base64: &str,
) -> Result<crate::schema::compose_template::ProcessedTemplate> {
    client
        .mutate(
            "compose.processTemplate",
            &serde_json::json!({ "composeId": compose_id, "base64": base64 }),
        )
        .await
}

/// `compose.import`: substitúe compose, variables, mounts e dominios polos do template.
pub async fn import(
    client: &Client,
    compose_id: &str,
    base64: &str,
) -> Result<crate::schema::compose_template::ImportResult> {
    let result: Option<crate::schema::compose_template::ImportResult> = client
        .mutate("compose.import", &serde_json::json!({ "composeId": compose_id, "base64": base64 }))
        .await?;
    Ok(result.unwrap_or_default())
}

/// `apiCreateCompose`
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCompose {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub environment_id: String,
    pub compose_type: String,
    pub app_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_id: Option<String>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedCompose {
    pub compose_id: String,
}

pub async fn create(client: &Client, input: &CreateCompose) -> Result<CreatedCompose> {
    client.mutate("compose.create", input).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewTemplate {
    pub app_name: String,
    pub base64: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_id: Option<String>,
}

/// Resultado de `compose.previewTemplate`: o compose e o que se vai crear.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct TemplateInfo {
    #[serde(default)]
    pub compose: String,
    pub template: TemplateDetails,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct TemplateDetails {
    #[serde(default)]
    pub domains: Vec<TemplateDomain>,
    #[serde(default)]
    pub envs: Vec<String>,
    #[serde(default)]
    pub mounts: Vec<TemplateMount>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateDomain {
    pub service_name: String,
    #[serde(default)]
    pub port: Value,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub host: Option<String>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateMount {
    pub file_path: String,
    #[serde(default)]
    pub content: String,
}

pub async fn preview_template(client: &Client, input: &PreviewTemplate) -> Result<TemplateInfo> {
    client.mutate("compose.previewTemplate", input).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportInput<'a> {
    compose_id: &'a str,
    base64: &'a str,
}

/// `compose.import`: devolve os dominios que o rol non permitiu crear.
pub async fn import_template(client: &Client, compose_id: &str, base64: &str) -> Result<Vec<String>> {
    let value: Value = client
        .mutate("compose.import", &ImportInput { compose_id, base64 })
        .await?;
    Ok(value
        .get("skippedDomains")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
        .unwrap_or_default())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BaseUrl<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    base_url: Option<&'a str>,
}

/// Template do catálogo (`meta.json` de templates.dokploy.com ou da `baseUrl`).
#[derive(Debug, Clone, serde::Deserialize)]
pub struct TemplateMetadata {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub logo: String,
    #[serde(default)]
    pub links: TemplateLinks,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct TemplateLinks {
    #[serde(default)]
    pub github: Option<String>,
    #[serde(default)]
    pub website: Option<String>,
    #[serde(default)]
    pub docs: Option<String>,
}

pub async fn templates(client: &Client, base_url: Option<&str>) -> Result<Vec<TemplateMetadata>> {
    client.query_with("compose.templates", &BaseUrl { base_url }).await
}

pub async fn get_tags(client: &Client, base_url: Option<&str>) -> Result<Vec<String>> {
    client.query_with("compose.getTags", &BaseUrl { base_url }).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeployTemplate {
    pub environment_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_id: Option<String>,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
}

/// `compose.deployTemplate`: devolve os dominios que o rol non permitiu crear.
pub async fn deploy_template(client: &Client, input: &DeployTemplate) -> Result<Vec<String>> {
    let value: Value = client.mutate("compose.deployTemplate", input).await?;
    Ok(value
        .get("skippedDomains")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
        .unwrap_or_default())
}

// --- Páxina do compose (`services/compose/$composeId.tsx`) ---

/// `compose.one`
pub async fn one(client: &Client, compose_id: &str) -> Result<crate::schema::compose::Compose> {
    client.query_with("compose.one", &ById { compose_id }).await
}

/// `compose.one` como JSON enteiro (para compoñentes compartidos con application).
pub async fn one_value(client: &Client, compose_id: &str) -> Result<Value> {
    client.query_with("compose.one", &ById { compose_id }).await
}

/// `compose.update({ composeId, ...fields })`: `input` xa leva o `composeId`.
pub async fn update(client: &Client, input: &Value) -> Result<()> {
    client.mutate::<_, Value>("compose.update", input).await.map(drop)
}

/// `compose.deploy({ composeId, freshVolumes: true })` ("Deploy with Fresh Volumes").
pub async fn deploy_fresh_volumes(client: &Client, compose_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>(
            "compose.deploy",
            &serde_json::json!({ "composeId": compose_id, "freshVolumes": true }),
        )
        .await
        .map(drop)
}

pub async fn disconnect_git_provider(client: &Client, compose_id: &str) -> Result<()> {
    mutate(client, "compose.disconnectGitProvider", compose_id).await
}

/// `compose.getConvertedCompose`: o YAML cos dominios engadidos.
pub async fn get_converted_compose(client: &Client, compose_id: &str) -> Result<String> {
    client.query_with("compose.getConvertedCompose", &ById { compose_id }).await
}

/// `compose.fetchSourceType`: clona o repositorio e devolve o `sourceType`.
pub async fn fetch_source_type(client: &Client, compose_id: &str) -> Result<()> {
    mutate(client, "compose.fetchSourceType", compose_id).await
}

/// `compose.getDefaultCommand`: `docker compose ...` que usa Dokploy ao despregar.
pub async fn get_default_command(client: &Client, compose_id: &str) -> Result<String> {
    client.query_with("compose.getDefaultCommand", &ById { compose_id }).await
}

/// `compose.isolatedDeployment({ composeId, suffix })`: previsualiza o compose illado.
pub async fn isolated_deployment(client: &Client, compose_id: &str, suffix: &str) -> Result<String> {
    client
        .mutate(
            "compose.isolatedDeployment",
            &serde_json::json!({ "composeId": compose_id, "suffix": suffix }),
        )
        .await
}
