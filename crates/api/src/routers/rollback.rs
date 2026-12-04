//! `apps/dokploy/server/api/routers/rollbacks.ts` (router `rollback`)

use serde_json::{Value, json};

use crate::{Client, Result};

/// `rollback.rollback`: volve á imaxe gardada dese despregue.
pub async fn rollback(client: &Client, rollback_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("rollback.rollback", &json!({ "rollbackId": rollback_id }))
        .await
        .map(drop)
}
