//! `apps/dokploy/server/api/routers/proprietary/license-key.ts` (router `licenseKey`)

use crate::{Client, Result};

pub async fn have_valid_license_key(client: &Client) -> Result<bool> {
    client.query("licenseKey.haveValidLicenseKey").await
}
