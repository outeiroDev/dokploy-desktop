//! `apps/dokploy/server/api/routers/mount.ts` (router `mounts`).

use crate::schema::volume_backup::NamedMount;
use crate::{Client, Result};

/// `mounts.allNamedByApplicationId`: os volumes con nome do contedor da aplicación.
pub async fn all_named_by_application_id(client: &Client, application_id: &str) -> Result<Vec<NamedMount>> {
    client
        .query_with("mounts.allNamedByApplicationId", &[("applicationId", application_id)])
        .await
}
