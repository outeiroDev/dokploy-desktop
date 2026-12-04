//! `apps/dokploy/server/api/routers/destination.ts`

use crate::schema::destination::Destination;
use crate::{Client, Result};

pub async fn all(client: &Client) -> Result<Vec<Destination>> {
    client.query("destination.all").await
}

/// `destination.all` co tipo que usan os volume backups.
pub async fn all_volume(client: &Client) -> Result<Vec<crate::schema::volume_backup::Destination>> {
    client.query("destination.all").await
}
