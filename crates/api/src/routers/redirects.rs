//! `apps/dokploy/server/api/routers/redirects.ts`

use serde_json::{Value, json};

use crate::schema::redirects::{Redirect, RedirectInput};
use crate::{Client, Result};

pub async fn create(client: &Client, input: &RedirectInput) -> Result<()> {
    client.mutate::<_, Value>("redirects.create", input).await.map(drop)
}

pub async fn one(client: &Client, redirect_id: &str) -> Result<Redirect> {
    client.query_with("redirects.one", &[("redirectId", redirect_id)]).await
}

pub async fn delete(client: &Client, redirect_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("redirects.delete", &json!({ "redirectId": redirect_id }))
        .await
        .map(drop)
}

pub async fn update(client: &Client, input: &RedirectInput) -> Result<()> {
    client.mutate::<_, Value>("redirects.update", input).await.map(drop)
}
