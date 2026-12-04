//! `apps/dokploy/server/api/routers/docker-disk-usage.ts` (router `dockerDiskUsage`)

use serde_json::Value;

use super::docker::ServerInput;
use crate::schema::docker::{BuildCacheEntry, DiskUsageItem};
use crate::{Client, Result};

pub async fn get_disk_usage(client: &Client, server_id: Option<&str>) -> Result<Vec<DiskUsageItem>> {
    client.query_with("dockerDiskUsage.getDiskUsage", &ServerInput::new(server_id)).await
}

pub async fn get_build_cache(client: &Client, server_id: Option<&str>) -> Result<Vec<BuildCacheEntry>> {
    client.query_with("dockerDiskUsage.getBuildCache", &ServerInput::new(server_id)).await
}

pub async fn prune_build_cache(client: &Client, server_id: Option<&str>) -> Result<()> {
    client
        .mutate::<_, Value>("dockerDiskUsage.pruneBuildCache", &ServerInput::new(server_id))
        .await
        .map(drop)
}
