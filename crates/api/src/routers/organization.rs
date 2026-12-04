//! `apps/dokploy/server/api/routers/organization.ts`

use crate::schema::Organization;
use crate::{Client, Result};

pub async fn active(client: &Client) -> Result<Option<Organization>> {
    client.query("organization.active").await
}
