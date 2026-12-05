//! `apps/dokploy/server/api/routers/patch.ts`
//!
//! `type` é `"application"` ou `"compose"` (o servizo ao que pertencen os patches).

use serde_json::{Value, json};

use crate::schema::patch::{DirectoryEntry, Patch};
use crate::{Client, Result};

pub async fn one(client: &Client, patch_id: &str) -> Result<Patch> {
    client.query_with("patch.one", &[("patchId", patch_id)]).await
}

pub async fn by_entity_id(client: &Client, id: &str, r#type: &str) -> Result<Vec<Patch>> {
    client.query_with("patch.byEntityId", &[("id", id), ("type", r#type)]).await
}

/// `patch.update`: só os campos que se pasan (`content`, `type`...).
pub async fn update(client: &Client, patch_id: &str, fields: Value) -> Result<()> {
    let mut input = fields;
    input["patchId"] = patch_id.into();
    client.mutate::<_, Value>("patch.update", &input).await.map(drop)
}

pub async fn delete(client: &Client, patch_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("patch.delete", &json!({ "patchId": patch_id }))
        .await
        .map(drop)
}

pub async fn toggle_enabled(client: &Client, patch_id: &str, enabled: bool) -> Result<()> {
    client
        .mutate::<_, Value>("patch.toggleEnabled", &json!({ "patchId": patch_id, "enabled": enabled }))
        .await
        .map(drop)
}

/// `patch.ensureRepo`: clona (ou actualiza) o repo e devolve a súa ruta.
pub async fn ensure_repo(client: &Client, id: &str, r#type: &str) -> Result<String> {
    client
        .mutate("patch.ensureRepo", &json!({ "id": id, "type": r#type }))
        .await
}

pub async fn read_repo_directories(
    client: &Client,
    id: &str,
    r#type: &str,
    repo_path: &str,
) -> Result<Vec<DirectoryEntry>> {
    client
        .query_with(
            "patch.readRepoDirectories",
            &[("id", id), ("type", r#type), ("repoPath", repo_path)],
        )
        .await
}

pub async fn read_repo_file(client: &Client, id: &str, r#type: &str, file_path: &str) -> Result<String> {
    client
        .query_with("patch.readRepoFile", &[("id", id), ("type", r#type), ("filePath", file_path)])
        .await
}

/// `patch.saveFileAsPatch` (`patch_type`: `create` | `update`).
pub async fn save_file_as_patch(
    client: &Client,
    id: &str,
    r#type: &str,
    file_path: &str,
    content: &str,
    patch_type: &str,
) -> Result<()> {
    let input = json!({
        "id": id,
        "type": r#type,
        "filePath": file_path,
        "content": content,
        "patchType": patch_type,
    });
    client.mutate::<_, Value>("patch.saveFileAsPatch", &input).await.map(drop)
}

pub async fn mark_file_for_deletion(client: &Client, id: &str, r#type: &str, file_path: &str) -> Result<()> {
    client
        .mutate::<_, Value>(
            "patch.markFileForDeletion",
            &json!({ "id": id, "type": r#type, "filePath": file_path }),
        )
        .await
        .map(drop)
}

/// `patch.cleanPatchRepos`: borra a caché de repos de parches do servidor.
pub async fn clean_patch_repos(client: &Client, server_id: Option<&str>) -> Result<()> {
    client
        .mutate::<_, Value>("patch.cleanPatchRepos", &crate::routers::settings::server_input(server_id))
        .await
        .map(drop)
}
