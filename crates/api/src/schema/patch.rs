//! `packages/server/src/db/schema/patch.ts`

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Patch {
    pub patch_id: String,
    /// `create` | `update` | `delete`
    pub r#type: String,
    pub file_path: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub content: String,
}

/// Elemento da árbore de `patch.readRepoDirectories`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryEntry {
    pub name: String,
    pub path: String,
    /// `file` | `directory`
    pub r#type: String,
    #[serde(default)]
    pub children: Option<Vec<DirectoryEntry>>,
}

impl DirectoryEntry {
    pub fn is_dir(&self) -> bool {
        self.r#type == "directory"
    }
}
