//! `packages/server/src/db/schema/cloud-server.ts` e as saídas de
//! `routers/proprietary/cloud-server.ts` (plans e rexións de `utils/digitalocean.ts`).

use serde::{Deserialize, Serialize};

/// Unha fila de `cloudServer.list` (`cloud_server` + `server`, `countryCode` e `regionName`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CloudServer {
    pub cloud_server_id: String,
    pub server_id: Option<String>,
    pub plan: String,
    /// `provisioning | configuring | ready | upgrading | error | suspended | terminating`
    pub status: String,
    pub provider_vm_id: Option<String>,
    pub zone: String,
    pub ip_address: Option<String>,
    pub hostname: Option<String>,
    pub stripe_subscription_id: Option<String>,
    pub suspended_at: Option<String>,
    pub bandwidth_bytes: f64,
    pub error_message: Option<String>,
    pub created_at: String,
    pub server: Option<LinkedServer>,
    pub country_code: Option<String>,
    pub region_name: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LinkedServer {
    pub server_id: String,
    pub name: String,
}

/// `DokployPlan`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Plan {
    pub id: String,
    pub name: String,
    pub price_cents: i64,
    pub cpus: u32,
    pub memory_gb: u32,
    pub storage_gb: u32,
    pub transfer_tb: u32,
}

/// `DigitalOceanRegion`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DataCenter {
    pub id: String,
    pub description: String,
    pub continent: String,
    pub country_code: String,
    pub plans: Vec<String>,
}

/// `getCloudServerVmInfo`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VmInfo {
    /// `new | active | off | archive`
    pub status: String,
    pub private_ip: Option<String>,
    pub os: String,
    pub region_name: String,
}

/// Unha acción de DigitalOcean (`powerAction`, `powerActionStatus`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct PowerAction {
    pub id: i64,
    /// `in-progress | completed | errored`
    pub status: String,
}

/// `FirewallRule` (`firewallRuleSchema`): sen `ports` cando é `icmp`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirewallRule {
    pub protocol: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ports: Option<String>,
    #[serde(default)]
    pub sources: Vec<String>,
}

/// `getCloudServerFirewall`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Firewall {
    pub enabled: bool,
    pub system_rules: Vec<FirewallRule>,
    pub rules: Vec<FirewallRule>,
}

/// `previewCloudServerUpgrade`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UpgradePreview {
    pub amount_due: i64,
    pub new_monthly_amount: i64,
    pub currency: String,
    pub proration_date: i64,
}
