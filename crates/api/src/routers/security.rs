//! `apps/dokploy/server/api/routers/security.ts`

use serde_json::{Value, json};

use crate::schema::security::{Security, SecurityInput};
use crate::{Client, Result};

pub async fn create(client: &Client, input: &SecurityInput) -> Result<()> {
    client.mutate::<_, Value>("security.create", input).await.map(drop)
}

pub async fn one(client: &Client, security_id: &str) -> Result<Security> {
    client.query_with("security.one", &[("securityId", security_id)]).await
}

pub async fn delete(client: &Client, security_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("security.delete", &json!({ "securityId": security_id }))
        .await
        .map(drop)
}

pub async fn update(client: &Client, input: &SecurityInput) -> Result<()> {
    client.mutate::<_, Value>("security.update", input).await.map(drop)
}
