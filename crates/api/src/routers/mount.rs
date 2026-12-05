//! `apps/dokploy/server/api/routers/mount.ts` (router `mounts`).

use crate::schema::mount::{CreateMount, Mount, UpdateMount};
use crate::schema::volume_backups::NamedMount;
use crate::{Client, Result};
use serde_json::{Value, json};

pub async fn create(client: &Client, input: &CreateMount) -> Result<()> {
    client.mutate::<_, Value>("mounts.create", input).await.map(drop)
}

pub async fn remove(client: &Client, mount_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("mounts.remove", &json!({ "mountId": mount_id }))
        .await
        .map(drop)
}

pub async fn one(client: &Client, mount_id: &str) -> Result<Mount> {
    client.query_with("mounts.one", &[("mountId", mount_id)]).await
}

/// `mounts.readFileContent`: contido actual do ficheiro no disco (`null` se non existe).
pub async fn read_file_content(client: &Client, mount_id: &str) -> Result<Option<String>> {
    client.query_with("mounts.readFileContent", &[("mountId", mount_id)]).await
}

pub async fn update(client: &Client, input: &UpdateMount) -> Result<()> {
    client.mutate::<_, Value>("mounts.update", input).await.map(drop)
}

/// `mounts.allNamedByApplicationId`: os volumes con nome do contedor da aplicación.
pub async fn all_named_by_application_id(client: &Client, application_id: &str) -> Result<Vec<NamedMount>> {
    client
        .query_with("mounts.allNamedByApplicationId", &[("applicationId", application_id)])
        .await
}
