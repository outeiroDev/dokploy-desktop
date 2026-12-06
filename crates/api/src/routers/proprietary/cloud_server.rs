//! `apps/dokploy/server/api/routers/proprietary/cloud-server.ts` (router `cloudServer`,
//! todo `ownerProcedure`).

use serde_json::{Value, json};

use crate::schema::cloud_server::{
    CloudServer, DataCenter, Firewall, FirewallRule, Plan, PowerAction, UpgradePreview, VmInfo,
};
use crate::{Client, Result};

pub async fn get_plans(client: &Client) -> Result<Vec<Plan>> {
    client.query("cloudServer.getPlans").await
}

pub async fn get_data_centers(client: &Client) -> Result<Vec<DataCenter>> {
    client.query("cloudServer.getDataCenters").await
}

pub async fn list(client: &Client) -> Result<Vec<CloudServer>> {
    client.query("cloudServer.list").await
}

/// `cloudServer.creditBalance`: céntimos de crédito.
pub async fn credit_balance(client: &Client) -> Result<i64> {
    client.query("cloudServer.creditBalance").await
}

/// `cloudServer.purchase`: a URL do Checkout de Stripe.
pub async fn purchase(client: &Client, plan: &str, zone: &str) -> Result<String> {
    let value: Value = client.mutate("cloudServer.purchase", &json!({ "plan": plan, "zone": zone })).await?;
    Ok(value.get("url").and_then(Value::as_str).unwrap_or_default().to_string())
}

pub async fn delete(client: &Client, cloud_server_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("cloudServer.delete", &json!({ "cloudServerId": cloud_server_id }))
        .await
        .map(drop)
}

pub async fn reconnect(client: &Client, cloud_server_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("cloudServer.reconnect", &json!({ "cloudServerId": cloud_server_id }))
        .await
        .map(drop)
}

pub async fn vm_info(client: &Client, cloud_server_id: &str) -> Result<VmInfo> {
    client.query_with("cloudServer.vmInfo", &[("cloudServerId", cloud_server_id)]).await
}

/// `cloudServer.powerAction` (`reboot | shutdown | power_on`).
pub async fn power_action(client: &Client, cloud_server_id: &str, action: &str) -> Result<PowerAction> {
    client
        .mutate("cloudServer.powerAction", &json!({ "cloudServerId": cloud_server_id, "action": action }))
        .await
}

/// Pola ruta tRPC: `actionId` é `z.number()` e na query REST chegaría como texto.
pub async fn power_action_status(client: &Client, cloud_server_id: &str, action_id: i64) -> Result<PowerAction> {
    client
        .trpc_query(
            "cloudServer.powerActionStatus",
            &json!({ "cloudServerId": cloud_server_id, "actionId": action_id }),
        )
        .await
}

pub async fn upgrade_options(client: &Client, cloud_server_id: &str) -> Result<Vec<Plan>> {
    client.query_with("cloudServer.upgradeOptions", &[("cloudServerId", cloud_server_id)]).await
}

pub async fn upgrade_preview(client: &Client, cloud_server_id: &str, plan: &str) -> Result<UpgradePreview> {
    client
        .query_with("cloudServer.upgradePreview", &[("cloudServerId", cloud_server_id), ("plan", plan)])
        .await
}

pub async fn upgrade(client: &Client, cloud_server_id: &str, plan: &str, proration_date: i64) -> Result<()> {
    client
        .mutate::<_, Value>(
            "cloudServer.upgrade",
            &json!({ "cloudServerId": cloud_server_id, "plan": plan, "prorationDate": proration_date }),
        )
        .await
        .map(drop)
}

pub async fn firewall(client: &Client, cloud_server_id: &str) -> Result<Firewall> {
    client.query_with("cloudServer.firewall", &[("cloudServerId", cloud_server_id)]).await
}

pub async fn update_firewall(client: &Client, cloud_server_id: &str, rules: &[FirewallRule]) -> Result<Firewall> {
    client
        .mutate("cloudServer.updateFirewall", &json!({ "cloudServerId": cloud_server_id, "rules": rules }))
        .await
}

pub async fn disable_firewall(client: &Client, cloud_server_id: &str) -> Result<Firewall> {
    client
        .mutate("cloudServer.disableFirewall", &json!({ "cloudServerId": cloud_server_id }))
        .await
}
