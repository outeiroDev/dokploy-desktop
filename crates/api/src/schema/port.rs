//! `packages/server/src/db/schema/port.ts`

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Port {
    pub port_id: String,
    pub published_port: i64,
    /// `ingress` | `host`
    #[serde(default)]
    pub publish_mode: Option<String>,
    pub target_port: i64,
    /// `tcp` | `udp`
    pub protocol: String,
}

/// `apiCreatePort` / `apiUpdatePort` (con `portId` ao actualizar).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub application_id: Option<String>,
    pub published_port: i64,
    pub publish_mode: String,
    pub target_port: i64,
    pub protocol: String,
}
