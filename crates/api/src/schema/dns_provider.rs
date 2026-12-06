//! `packages/server/src/db/schema/dns-provider.ts` (`dns_provider`) e os tipos de
//! `packages/server/src/utils/dns/types.ts` (`DnsZone`, `DnsRecord`).
//!
//! Os provedores son os de v0.31.8 (`cloudflare`, `route53`, `porkbun`, `infomaniak`, `ovh`),
//! os mesmos que en canary.

use serde::{Deserialize, Serialize};

/// `dnsRecordTypes`: os tipos que se poden crear ou editar.
pub const DNS_RECORD_TYPES: [&str; 9] = ["A", "AAAA", "CNAME", "MX", "TXT", "NS", "SRV", "CAA", "PTR"];

/// `proxiableDnsRecordTypes`: os que Cloudflare pode pasar polo proxy.
pub const PROXIABLE_DNS_RECORD_TYPES: [&str; 3] = ["A", "AAAA", "CNAME"];

/// `DNS_SECRET_MASK`: o que devolven `all`/`one` no lugar dos segredos. Se se manda
/// tal cal en `update`/`testConnection`, o servidor mantén o valor gardado.
pub const DNS_SECRET_MASK: &str = "********";

/// `ovhApiEndpoints`
pub const OVH_API_ENDPOINTS: [&str; 7] = [
    "ovh-eu",
    "ovh-ca",
    "ovh-us",
    "kimsufi-eu",
    "kimsufi-ca",
    "soyoustart-eu",
    "soyoustart-ca",
];

/// `dnsProviderConfigSchema` (unión discriminada por `providerType`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "providerType", rename_all = "lowercase", rename_all_fields = "camelCase")]
pub enum DnsProviderConfig {
    Cloudflare {
        api_token: String,
    },
    Route53 {
        access_key_id: String,
        secret_access_key: String,
    },
    Porkbun {
        api_key: String,
        secret_api_key: String,
    },
    Infomaniak {
        api_token: String,
    },
    Ovh {
        #[serde(default = "default_ovh_endpoint")]
        endpoint: String,
        application_key: String,
        application_secret: String,
        consumer_key: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        zone: Option<String>,
    },
}

fn default_ovh_endpoint() -> String {
    "ovh-eu".into()
}

impl DnsProviderConfig {
    /// O valor de `providerType`.
    pub fn provider_type(&self) -> &'static str {
        match self {
            Self::Cloudflare { .. } => "cloudflare",
            Self::Route53 { .. } => "route53",
            Self::Porkbun { .. } => "porkbun",
            Self::Infomaniak { .. } => "infomaniak",
            Self::Ovh { .. } => "ovh",
        }
    }
}

/// Fila de `dns_provider` (co `config` xa enmascarado por `maskDnsProviderConfig`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsProvider {
    pub dns_provider_id: String,
    pub name: String,
    pub provider_type: String,
    pub config: DnsProviderConfig,
    #[serde(default)]
    pub created_at: Option<String>,
}

/// `DnsZone`
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DnsZone {
    pub id: String,
    pub name: String,
}

/// `DnsRecord`
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct DnsRecord {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    pub content: String,
    pub ttl: i64,
    #[serde(default)]
    pub proxied: Option<bool>,
}

/// Campos de `dnsRecordFieldsSchema` (`createRecord` / `updateRecord`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DnsRecordInput {
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ttl: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxied: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trip() {
        let ovh = DnsProviderConfig::Ovh {
            endpoint: "ovh-ca".into(),
            application_key: "k".into(),
            application_secret: "s".into(),
            consumer_key: "c".into(),
            zone: None,
        };
        let json = serde_json::to_value(&ovh).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "providerType": "ovh",
                "endpoint": "ovh-ca",
                "applicationKey": "k",
                "applicationSecret": "s",
                "consumerKey": "c",
            })
        );
        let r53: DnsProviderConfig = serde_json::from_value(serde_json::json!({
            "providerType": "route53",
            "accessKeyId": "AKIA",
            "secretAccessKey": "********",
        }))
        .unwrap();
        assert_eq!(r53.provider_type(), "route53");
    }

    #[test]
    fn record_input_skips_empty_fields() {
        let input = DnsRecordInput {
            kind: "A".into(),
            name: "app.example.com".into(),
            content: "203.0.113.10".into(),
            ttl: None,
            proxied: None,
        };
        assert_eq!(
            serde_json::to_value(&input).unwrap(),
            serde_json::json!({ "type": "A", "name": "app.example.com", "content": "203.0.113.10" })
        );
    }
}
