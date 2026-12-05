//! `packages/server/src/db/schema/mount.ts`

use serde::{Deserialize, Serialize};

/// Fila de `mount` (`application.one().mounts`, `<db>.one().mounts`, `mounts.one`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mount {
    #[serde(default)]
    pub mount_id: String,
    /// `bind` | `volume` | `file`
    pub r#type: String,
    #[serde(default)]
    pub host_path: Option<String>,
    #[serde(default)]
    pub volume_name: Option<String>,
    #[serde(default)]
    pub file_path: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub mount_path: String,
}

/// `apiCreateMount`
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateMount {
    pub service_id: String,
    pub service_type: String,
    pub r#type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    pub mount_path: String,
}

/// `apiUpdateMount`
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMount {
    pub mount_id: String,
    pub r#type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    pub mount_path: String,
    /// Contido lido do disco ao abrir o diálogo (detecta cambios concorrentes):
    /// `None` non se envía; `Some(None)` = o ficheiro non existía (`null`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected_content: Option<Option<String>>,
}
