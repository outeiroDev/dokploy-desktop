//! `apps/dokploy/server/api/routers/registry.ts`

use serde_json::Value;

use crate::{Client, Result};

pub async fn all(client: &Client) -> Result<Vec<Value>> {
    client.query("registry.all").await
}
