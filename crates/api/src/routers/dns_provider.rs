//! `apps/dokploy/server/api/routers/dns-provider.ts`
//!
//! Igual en v0.31.8 e en canary. As mutations levan `requireSensitiveVerification`,
//! que deixa pasar sempre as peticións con `x-api-key`.

use serde::Serialize;
use serde_json::{Value, json};

use crate::schema::dns_provider::{DnsProvider, DnsProviderConfig, DnsRecord, DnsRecordInput, DnsZone};
use crate::{Client, Result};

/// `dnsProvider.all` (ordenados por nome, cos segredos enmascarados).
pub async fn all(client: &Client) -> Result<Vec<DnsProvider>> {
    client.query("dnsProvider.all").await
}

/// `dnsProvider.one`
pub async fn one(client: &Client, dns_provider_id: &str) -> Result<DnsProvider> {
    client.query_with("dnsProvider.one", &[("dnsProviderId", dns_provider_id)]).await
}

/// `dnsProvider.create`
pub async fn create(client: &Client, name: &str, config: &DnsProviderConfig) -> Result<()> {
    client
        .mutate::<_, Value>("dnsProvider.create", &json!({ "name": name, "config": config }))
        .await
        .map(drop)
}

/// `dnsProvider.update`: os segredos co valor `DNS_SECRET_MASK` mantéñense.
pub async fn update(client: &Client, dns_provider_id: &str, name: &str, config: &DnsProviderConfig) -> Result<()> {
    client
        .mutate::<_, Value>(
            "dnsProvider.update",
            &json!({ "dnsProviderId": dns_provider_id, "name": name, "config": config }),
        )
        .await
        .map(drop)
}

/// `dnsProvider.remove`
pub async fn remove(client: &Client, dns_provider_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("dnsProvider.remove", &json!({ "dnsProviderId": dns_provider_id }))
        .await
        .map(drop)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TestInput<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    dns_provider_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    config: Option<&'a DnsProviderConfig>,
}

/// `dnsProvider.testConnection`: con `dns_provider_id`, os segredos enmascarados do
/// `config` cóllense do provedor gardado.
pub async fn test_connection(
    client: &Client,
    dns_provider_id: Option<&str>,
    config: Option<&DnsProviderConfig>,
) -> Result<()> {
    client
        .mutate::<_, Value>("dnsProvider.testConnection", &TestInput { dns_provider_id, config })
        .await
        .map(drop)
}

/// `dnsProvider.listZones`
pub async fn list_zones(client: &Client, dns_provider_id: &str) -> Result<Vec<DnsZone>> {
    client.query_with("dnsProvider.listZones", &[("dnsProviderId", dns_provider_id)]).await
}

/// `dnsProvider.listRecords`
pub async fn list_records(client: &Client, dns_provider_id: &str, zone_id: &str) -> Result<Vec<DnsRecord>> {
    client
        .query_with(
            "dnsProvider.listRecords",
            &[("dnsProviderId", dns_provider_id), ("zoneId", zone_id)],
        )
        .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RecordInput<'a> {
    dns_provider_id: &'a str,
    zone_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    record_id: Option<&'a str>,
    #[serde(flatten)]
    record: &'a DnsRecordInput,
}

/// `dnsProvider.createRecord`
pub async fn create_record(client: &Client, dns_provider_id: &str, zone_id: &str, record: &DnsRecordInput) -> Result<()> {
    let input = RecordInput {
        dns_provider_id,
        zone_id,
        record_id: None,
        record,
    };
    client.mutate::<_, Value>("dnsProvider.createRecord", &input).await.map(drop)
}

/// `dnsProvider.updateRecord`
pub async fn update_record(
    client: &Client,
    dns_provider_id: &str,
    zone_id: &str,
    record_id: &str,
    record: &DnsRecordInput,
) -> Result<()> {
    let input = RecordInput {
        dns_provider_id,
        zone_id,
        record_id: Some(record_id),
        record,
    };
    client.mutate::<_, Value>("dnsProvider.updateRecord", &input).await.map(drop)
}

/// `dnsProvider.deleteRecord`
pub async fn delete_record(client: &Client, dns_provider_id: &str, zone_id: &str, record_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>(
            "dnsProvider.deleteRecord",
            &json!({ "dnsProviderId": dns_provider_id, "zoneId": zone_id, "recordId": record_id }),
        )
        .await
        .map(drop)
}
