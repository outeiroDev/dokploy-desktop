//! `apps/dokploy/server/api/routers/proprietary/whitelabeling.ts`

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{Client, Result};

/// `whitelabelingConfigSchema` (`db/schema/web-server-settings.ts`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WhitelabelingConfig {
    pub app_name: Option<String>,
    pub app_description: Option<String>,
    pub logo_url: Option<String>,
    pub favicon_url: Option<String>,
    pub custom_css: Option<String>,
    pub login_logo_url: Option<String>,
    pub support_url: Option<String>,
    pub docs_url: Option<String>,
    pub error_page_title: Option<String>,
    pub error_page_description: Option<String>,
    pub footer_text: Option<String>,
    pub og_image_url: Option<String>,
    pub password_reset_guide: Option<String>,
    pub support_email: Option<String>,
    pub logo_light_url: Option<String>,
    pub login_logo_light_url: Option<String>,
    pub favicon_light_url: Option<String>,
    pub dual_mode_branding: bool,
}

/// `whitelabeling.get`: `null` en cloud ou sen licenza.
pub async fn get(client: &Client) -> Result<Option<WhitelabelingConfig>> {
    client.query("whitelabeling.get").await
}

pub async fn update(client: &Client, config: &WhitelabelingConfig) -> Result<()> {
    client
        .mutate::<_, Value>("whitelabeling.update", &json!({ "whitelabelingConfig": config }))
        .await
        .map(drop)
}

pub async fn reset(client: &Client) -> Result<()> {
    client.mutate::<_, Value>("whitelabeling.reset", &Map::new()).await.map(drop)
}
