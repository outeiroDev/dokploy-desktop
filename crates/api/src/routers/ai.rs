//! `apps/dokploy/server/api/routers/ai.ts` (o que usa o asistente de templates).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Client, Result};

/// Elemento de `ai.getAll` (sen a API key).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSettings {
    pub ai_id: String,
    pub name: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub is_enabled: bool,
}

pub async fn get_all(client: &Client) -> Result<Vec<AiSettings>> {
    client.query("ai.getAll").await
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct EnvVariable {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub value: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SuggestionDomain {
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: i64,
    #[serde(default)]
    pub service_name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConfigFile {
    #[serde(default)]
    pub file_path: String,
    #[serde(default)]
    pub content: String,
}

/// Variante suxerida pola IA (`Details` en `template-generator.tsx`).
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub short_description: String,
    #[serde(default)]
    pub docker_compose: String,
    #[serde(default)]
    pub env_variables: Vec<EnvVariable>,
    #[serde(default)]
    pub domains: Vec<SuggestionDomain>,
    #[serde(default)]
    pub config_files: Option<Vec<ConfigFile>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SuggestInput<'a> {
    ai_id: &'a str,
    input: &'a str,
    server_id: &'a str,
}

pub async fn suggest(client: &Client, ai_id: &str, input: &str, server_id: &str) -> Result<Vec<Suggestion>> {
    let value: Value = client
        .mutate("ai.suggest", &SuggestInput { ai_id, input, server_id })
        .await?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

/// `deploySuggestionSchema`
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeploySuggestion {
    pub environment_id: String,
    pub id: String,
    pub name: String,
    pub description: String,
    pub docker_compose: String,
    /// `NAME=value` por liña.
    pub env_variables: String,
    pub domains: Vec<SuggestionDomain>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_id: Option<String>,
    pub config_files: Vec<ConfigFile>,
}

/// `ai.deploy`: crea o compose; devolve os dominios que o rol non permitiu crear.
pub async fn deploy(client: &Client, input: &DeploySuggestion) -> Result<Vec<String>> {
    let value: Value = client.mutate("ai.deploy", input).await?;
    Ok(value
        .get("skippedDomains")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
        .unwrap_or_default())
}
