//! `apps/dokploy/server/api/routers/user.ts`

use serde_json::Value;

use crate::schema::{Member, Permissions};
use crate::{Client, Result};

pub async fn get(client: &Client) -> Result<Member> {
    client.query("user.get").await
}

pub async fn get_permissions(client: &Client) -> Result<Permissions> {
    client.query("user.getPermissions").await
}

pub async fn get_invitations(client: &Client) -> Result<Vec<Value>> {
    client.query("user.getInvitations").await
}

/// `user.getMetricsToken`: IP do servidor e configuración de métricas (monitorización paga).
pub async fn get_metrics_token(client: &Client) -> Result<Value> {
    client.query("user.getMetricsToken").await
}
