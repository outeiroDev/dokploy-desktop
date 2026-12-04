//! `apps/dokploy/server/api/routers/sensitive-action.ts`

use serde_json::{Map, Value};

use crate::{Client, Result};

/// `sensitiveAction.ensureVerified`: coa API key sempre se permite.
pub async fn ensure_verified(client: &Client) -> Result<()> {
    client
        .mutate::<_, Value>("sensitiveAction.ensureVerified", &Map::new())
        .await
        .map(drop)
}
