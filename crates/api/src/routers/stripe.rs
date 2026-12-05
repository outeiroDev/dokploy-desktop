//! `apps/dokploy/server/api/routers/stripe.ts` (só o que usa a UI de servidores).

use crate::{Client, Result};

/// `stripe.canCreateMoreServers` (fóra de cloud sempre `true`).
pub async fn can_create_more_servers(client: &Client) -> Result<bool> {
    client.query("stripe.canCreateMoreServers").await
}
