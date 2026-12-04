//! `apps/dokploy/server/api/routers/overview.ts`

use crate::schema::overview::{OverviewBackup, OverviewDomain, OverviewService};
use crate::{Client, Result};

pub async fn services(client: &Client) -> Result<Vec<OverviewService>> {
    client.query("overview.services").await
}

pub async fn backups(client: &Client) -> Result<Vec<OverviewBackup>> {
    client.query("overview.backups").await
}

pub async fn domains(client: &Client) -> Result<Vec<OverviewDomain>> {
    client.query("overview.domains").await
}
