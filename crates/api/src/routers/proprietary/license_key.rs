//! `apps/dokploy/server/api/routers/proprietary/license-key.ts` (router `licenseKey`)

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::{Client, Result};

pub async fn have_valid_license_key(client: &Client) -> Result<bool> {
    client.query("licenseKey.haveValidLicenseKey").await
}

/// `licenseKey.getEnterpriseSettings` (só owner).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EnterpriseSettings {
    pub enable_enterprise_features: bool,
    pub license_key: String,
}

pub async fn get_enterprise_settings(client: &Client) -> Result<EnterpriseSettings> {
    client.query("licenseKey.getEnterpriseSettings").await
}

/// `licenseKey.updateEnterpriseSettings { enableEnterpriseFeatures }`
pub async fn update_enterprise_settings(client: &Client, enable_enterprise_features: bool) -> Result<()> {
    client
        .mutate::<_, Value>(
            "licenseKey.updateEnterpriseSettings",
            &json!({ "enableEnterpriseFeatures": enable_enterprise_features }),
        )
        .await
        .map(drop)
}

/// `licenseKey.activate { licenseKey }`
pub async fn activate(client: &Client, license_key: &str) -> Result<()> {
    client
        .mutate::<_, Value>("licenseKey.activate", &json!({ "licenseKey": license_key }))
        .await
        .map(drop)
}

/// `licenseKey.validate`: `true` se a licenza é válida.
pub async fn validate(client: &Client) -> Result<bool> {
    let value: Value = client.mutate("licenseKey.validate", &Map::new()).await?;
    Ok(value.as_bool().unwrap_or(false))
}

/// `licenseKey.deactivate`
pub async fn deactivate(client: &Client) -> Result<()> {
    client
        .mutate::<_, Value>("licenseKey.deactivate", &Map::new())
        .await
        .map(drop)
}
