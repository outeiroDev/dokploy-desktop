//! `packages/server/src/db/schema/ai.ts`

use serde::{Deserialize, Serialize};

/// `ai.one`: a configuración con `apiKey` enmascarada (`AI_SECRET_MASK`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ai {
    pub ai_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub api_url: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub model: String,
    #[serde(default = "enabled")]
    pub is_enabled: bool,
}

fn enabled() -> bool {
    true
}

/// `apiCreateAi` (e `apiUpdateAi` con `aiId`).
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AiInput {
    pub name: String,
    pub api_url: String,
    pub api_key: String,
    pub model: String,
    pub is_enabled: bool,
}

/// `aiCustomProviderSchema`: un provedor propio da organización.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiCustomProvider {
    pub name: String,
    pub api_url: String,
}

/// Elemento de `ai.getModels` (`Model` de `select-ai-provider.ts`; só usamos `id`).
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
pub struct Model {
    #[serde(default)]
    pub id: String,
}
