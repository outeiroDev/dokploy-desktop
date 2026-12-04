//! `apps/dokploy/server/api/routers/proprietary/forward-auth.ts`

use serde_json::{Value, json};

use crate::{Client, Result};

/// `forwardAuth.setPreviewEnabled` (só pola ruta tRPC).
pub async fn set_preview_enabled(client: &Client, application_id: &str, enabled: bool) -> Result<()> {
    client
        .trpc_mutate::<_, Value>(
            "forwardAuth.setPreviewEnabled",
            &json!({ "applicationId": application_id, "enabled": enabled }),
        )
        .await
        .map(drop)
}
