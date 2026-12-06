//! `packages/server/src/db/schema/telemetry-provider.ts` + os tipos de
//! `packages/server/src/services/logs-and-metrics/types.ts` que devolve a API.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// `telemetryProvider` sen credenciais (`CREDENTIAL_COLUMNS`: `endpoint`, `apiKey`, `apiSecret`).
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TelemetryProvider {
    pub telemetry_provider_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub provider_type: String,
    #[serde(default)]
    pub signals: Vec<String>,
    #[serde(default)]
    pub extra_config: Option<Map<String, Value>>,
    #[serde(default)]
    pub enabled: bool,
}

/// `TelemetryProviderCredentialField`
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CredentialField {
    pub key: String,
    #[serde(default)]
    pub label: String,
    /// `"text" | "password" | "url"`
    #[serde(default, rename = "type")]
    pub field_type: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub signal: Option<String>,
    #[serde(default)]
    pub placeholder: Option<String>,
    #[serde(default)]
    pub help_text: Option<String>,
}

/// Elemento de `telemetryProvider.availableTypes` (un por adaptador).
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AvailableType {
    #[serde(rename = "type")]
    pub provider_type: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub docs_url: Option<String>,
    #[serde(default)]
    pub credential_fields: Vec<CredentialField>,
    #[serde(default)]
    pub signals: Vec<String>,
}

/// Elemento de `telemetryProvider.serverStatus` (`getVectorAgentTargets`).
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VectorAgentTarget {
    /// `null` = o servidor de Dokploy.
    #[serde(default)]
    pub server_id: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub ip_address: Option<String>,
    #[serde(default)]
    pub telemetry_provider_ids: Vec<String>,
    /// `"running" | "not-running" | "stopped" | "unknown"`
    #[serde(default)]
    pub status: String,
}

/// O que comparten `apiCreateTelemetryProvider`, `apiUpdateTelemetryProvider` e
/// `apiTestTelemetryProvider`. `Some(None)` envía `null` (borrar a credencial gardada).
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TelemetryProviderInput {
    pub name: String,
    pub provider_type: String,
    pub signals: Vec<String>,
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_secret: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra_config: Option<Map<String, Value>>,
}

/// Resposta de `testConnection` / `testConnectionById` e de `update` / `remove`
/// (só os campos que mira a UI).
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MutationResult {
    #[serde(default)]
    pub warning: Option<String>,
    #[serde(default)]
    pub reapplied: bool,
}
