//! `apps/dokploy/server/api/routers/telemetry-provider.ts`

use serde::Serialize;
use serde_json::{Value, json};

use crate::schema::telemetry_provider::{
    AvailableType, MutationResult, TelemetryProvider, TelemetryProviderInput, VectorAgentTarget,
};
use crate::{Client, Result};

/// `telemetryProvider.all`
pub async fn all(client: &Client) -> Result<Vec<TelemetryProvider>> {
    client.query("telemetryProvider.all").await
}

/// `telemetryProvider.one`
pub async fn one(client: &Client, telemetry_provider_id: &str) -> Result<TelemetryProvider> {
    client
        .query_with("telemetryProvider.one", &[("telemetryProviderId", telemetry_provider_id)])
        .await
}

/// `telemetryProvider.availableTypes`
pub async fn available_types(client: &Client) -> Result<Vec<AvailableType>> {
    client.query("telemetryProvider.availableTypes").await
}

/// `telemetryProvider.serverStatus`
pub async fn server_status(client: &Client) -> Result<Vec<VectorAgentTarget>> {
    client.query("telemetryProvider.serverStatus").await
}

/// `telemetryProvider.create`
pub async fn create(client: &Client, input: &TelemetryProviderInput) -> Result<()> {
    client
        .mutate::<_, Value>("telemetryProvider.create", input)
        .await
        .map(drop)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateInput<'a> {
    telemetry_provider_id: &'a str,
    #[serde(flatten)]
    input: &'a TelemetryProviderInput,
}

/// `telemetryProvider.update` (devolve `warning` e `reapplied`).
pub async fn update(
    client: &Client,
    telemetry_provider_id: &str,
    input: &TelemetryProviderInput,
) -> Result<MutationResult> {
    client
        .mutate("telemetryProvider.update", &UpdateInput { telemetry_provider_id, input })
        .await
}

/// `telemetryProvider.remove` (devolve `warning`).
pub async fn remove(client: &Client, telemetry_provider_id: &str) -> Result<MutationResult> {
    client
        .mutate("telemetryProvider.remove", &json!({ "telemetryProviderId": telemetry_provider_id }))
        .await
}

/// `telemetryProvider.testConnection` (`apiTestTelemetryProvider`).
pub async fn test_connection(client: &Client, input: &TelemetryProviderInput) -> Result<MutationResult> {
    client.mutate("telemetryProvider.testConnection", input).await
}

/// `telemetryProvider.testConnectionById`: `signals` só se cambiaron no formulario.
pub async fn test_connection_by_id(
    client: &Client,
    telemetry_provider_id: &str,
    signals: Option<&[String]>,
) -> Result<MutationResult> {
    let mut input = json!({ "telemetryProviderId": telemetry_provider_id });
    if let Some(signals) = signals {
        input["signals"] = json!(signals);
    }
    client.mutate("telemetryProvider.testConnectionById", &input).await
}

/// `telemetryProvider.deployOnServer` (`serverId: null` = o servidor de Dokploy).
pub async fn deploy_on_server(client: &Client, server_id: Option<&str>, provider_ids: &[String]) -> Result<()> {
    client
        .mutate::<_, Value>(
            "telemetryProvider.deployOnServer",
            &json!({ "serverId": server_id, "providerIds": provider_ids }),
        )
        .await
        .map(drop)
}

/// `telemetryProvider.removeOnServer`
pub async fn remove_on_server(client: &Client, server_id: Option<&str>) -> Result<()> {
    client
        .mutate::<_, Value>("telemetryProvider.removeOnServer", &json!({ "serverId": server_id }))
        .await
        .map(drop)
}
