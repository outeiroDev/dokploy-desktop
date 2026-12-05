//! `apps/dokploy/server/api/routers/proprietary/custom-role.ts`

use crate::schema::organization::CustomRole;
use crate::{Client, Result};

pub async fn all(client: &Client) -> Result<Vec<CustomRole>> {
    client.query("customRole.all").await
}
