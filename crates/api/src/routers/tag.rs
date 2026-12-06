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

/// `tag.one`
pub async fn one(client: &Client, tag_id: &str) -> Result<Tag> {
    client.query_with("tag.one", &[("tagId", tag_id)]).await
}

/// `tag.create`: devolve a etiqueta creada (co seu `tagId`).
pub async fn create(client: &Client, name: &str, color: Option<&str>) -> Result<Tag> {
    client.mutate("tag.create", &serde_json::json!({ "name": name, "color": color })).await
}

/// `tag.update`
pub async fn update(client: &Client, tag_id: &str, name: &str, color: Option<&str>) -> Result<()> {
    client
        .mutate::<_, Value>("tag.update", &serde_json::json!({ "tagId": tag_id, "name": name, "color": color }))
        .await
        .map(drop)
}

/// `tag.remove`
pub async fn remove(client: &Client, tag_id: &str) -> Result<()> {
    client.mutate::<_, Value>("tag.remove", &serde_json::json!({ "tagId": tag_id })).await.map(drop)
}
