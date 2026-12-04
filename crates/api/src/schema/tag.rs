//! `packages/server/src/db/schema/tag.ts` (`tags` + `project_tags`).

use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tag {
    pub tag_id: String,
    pub name: String,
    /// Cor en hex (`#22c55e`), opcional.
    #[serde(default)]
    pub color: Option<String>,
}

/// Fila de `project_tags`: `project.all` trae o `tag` aniñado, `project.one` polo menos o `tagId`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectTag {
    #[serde(default)]
    tag_id: Option<String>,
    #[serde(default)]
    pub tag: Option<Tag>,
}

impl ProjectTag {
    pub fn tag_id(&self) -> Option<&str> {
        self.tag_id
            .as_deref()
            .or(self.tag.as_ref().map(|t| t.tag_id.as_str()))
    }
}
