//! `apps/dokploy/server/api/routers/destination.ts`

use crate::schema::destination::Destination;
use crate::{Client, Result};

pub async fn all(client: &Client) -> Result<Vec<Destination>> {
    client.query("destination.all").await
}
