//! Respostas de `application.highAvailabilityStatus` e `application.highAvailabilityReplicas`
//! (`packages/server/src/services/high-availability.ts`).

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HighAvailabilityCheck {
    pub id: String,
    pub ok: bool,
    pub message: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HighAvailabilityStatus {
    pub enabled: bool,
    pub workers_only: bool,
    pub replicas: i64,
    #[serde(default)]
    pub nodes: i64,
    pub can_enable: bool,
    #[serde(default)]
    pub checks: Vec<HighAvailabilityCheck>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct HighAvailabilityReplica {
    pub node: String,
    pub state: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HighAvailabilityHealth {
    pub running: i64,
    #[serde(default)]
    pub degraded: Option<String>,
    #[serde(default)]
    pub can_rebalance: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct HighAvailabilityReplicas {
    #[serde(default)]
    pub tasks: Vec<HighAvailabilityReplica>,
    pub health: HighAvailabilityHealth,
}
