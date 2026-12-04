//! `packages/server/src/db/schema/sandbox.ts`

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sandbox {
    pub sandbox_id: String,
    pub name: String,
    #[serde(default)]
    pub server_id: Option<String>,
    pub image: String,
    #[serde(default)]
    pub template: Option<String>,
    #[serde(default)]
    pub container_id: Option<String>,
    /// `creating | running | killed | error`
    pub status: String,
    pub cpu: f64,
    pub memory_mb: i64,
    #[serde(default)]
    pub pids_limit: i64,
    pub timeout_ms: i64,
    #[serde(default)]
    pub expires_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub deadline_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub network_mode: String,
    #[serde(default)]
    pub workdir: String,
    #[serde(default)]
    pub user: Option<String>,
    #[serde(default)]
    pub runtime: Option<String>,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub server: Option<SandboxServer>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SandboxServer {
    pub name: String,
}

/// `sandbox.templates` (`SANDBOX_TEMPLATES`).
#[derive(Debug, Clone, Deserialize)]
pub struct SandboxTemplate {
    pub name: String,
    #[serde(default)]
    pub description: String,
}

/// `apiCreateSandbox`
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSandbox {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// `null` = servidor de Dokploy.
    pub server_id: Option<String>,
    pub cpu: f64,
    pub memory_mb: i64,
    pub timeout_ms: i64,
    pub network_mode: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub env_vars: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runtime: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sandbox() {
        let json = r#"{
            "sandboxId": "sb1", "name": "my-sandbox", "organizationId": "o", "serverId": null,
            "image": "python:3.12-slim", "template": "python", "containerId": null, "status": "running",
            "cpu": 1, "memoryMb": 512, "pidsLimit": 256, "timeoutMs": 300000,
            "expiresAt": "2026-12-04T17:00:00.000Z", "deadlineAt": "2026-12-05T16:00:00.000Z",
            "networkMode": "isolated", "workdir": "/workspace", "user": null, "runtime": null,
            "createdAt": "2026-12-04T16:55:00.000Z", "server": null
        }"#;
        let s: Sandbox = serde_json::from_str(json).unwrap();
        assert_eq!(s.cpu, 1.0);
        assert_eq!(s.timeout_ms, 300_000);
        assert!(s.server.is_none());
    }
}
