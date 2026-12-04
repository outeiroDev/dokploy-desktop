//! `apps/dokploy/server/api/routers/tag.ts`

use serde::Serialize;
use serde_json::Value;

use crate::schema::Tag;
use crate::{Client, Result};

pub async fn all(client: &Client) -> Result<Vec<Tag>> {
    client.query("tag.all").await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BulkAssign<'a> {
    project_id: &'a str,
    tag_ids: &'a [String],
}

/// Substitúe as etiquetas dun proxecto polas indicadas.
pub async fn bulk_assign(client: &Client, project_id: &str, tag_ids: &[String]) -> Result<()> {
    client
        .mutate::<_, Value>("tag.bulkAssign", &BulkAssign { project_id, tag_ids })
        .await
        .map(drop)
}
