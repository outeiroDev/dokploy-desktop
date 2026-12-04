//! `packages/server/src/db/schema/domain.ts` (+ as saídas de `domain.*`).

use serde::{Deserialize, Serialize};

/// Fila de `domain` (`domain.byApplicationId`, `domain.byComposeId`, `domain.one`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Domain {
    pub domain_id: String,
    pub host: String,
    pub https: bool,
    pub port: Option<u32>,
    pub path: Option<String>,
    pub internal_path: Option<String>,
    pub strip_path: bool,
    pub custom_entrypoint: Option<String>,
    pub service_name: Option<String>,
    pub domain_type: Option<String>,
    pub certificate_type: Option<String>,
    pub custom_cert_resolver: Option<String>,
    pub middlewares: Option<Vec<String>>,
    pub forward_auth_enabled: bool,
    /// `enabled` non existía en versións vellas: por defecto activo.
    #[serde(default = "enabled_default")]
    pub enabled: bool,
    pub created_at: Option<String>,
}

fn enabled_default() -> bool {
    true
}

/// Entrada de `domain.create` / `domain.update` (`apiCreateDomain` / `apiUpdateDomain`).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DomainInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub application_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compose_id: Option<String>,
    pub host: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub internal_path: Option<String>,
    pub strip_path: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u32>,
    /// `null` cando non se usa entrypoint propio.
    pub custom_entrypoint: Option<String>,
    pub https: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub certificate_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_cert_resolver: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service_name: Option<String>,
    pub domain_type: String,
    pub middlewares: Vec<String>,
}

/// Saída de `domain.create` / `domain.update`: só usamos os conflitos de certificado.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DomainSaved {
    pub certificate_conflicts: Vec<String>,
}

/// `domain.restriction`: `null` para roles estáticos ou sen patróns.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DomainRestriction {
    pub patterns: Vec<String>,
    pub require_https: bool,
}

/// `domain.validateDomain`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ValidateDomain {
    pub is_valid: bool,
    pub resolved_ip: Option<String>,
    pub error: Option<String>,
    pub cdn_provider: Option<String>,
    pub ip_mismatch: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_domain_rows() {
        let json = r#"[{
            "domainId": "qSx", "host": "o11y.example.com", "https": true, "port": 3000,
            "customEntrypoint": null, "path": "/", "serviceName": "grafana", "domainType": "compose",
            "createdAt": "2026-11-06T08:59:53.470Z", "certificateType": "letsencrypt",
            "internalPath": "/", "stripPath": false, "middlewares": [], "forwardAuthEnabled": false,
            "enabled": true, "compose": { "composeId": "s9b", "appName": "x", "name": "grafana" }
        }]"#;
        let list: Vec<Domain> = serde_json::from_str(json).unwrap();
        assert_eq!(list[0].port, Some(3000));
        assert_eq!(list[0].service_name.as_deref(), Some("grafana"));
        assert!(list[0].enabled);
    }

    #[test]
    fn input_sends_null_entrypoint() {
        let input = DomainInput {
            host: "a.com".into(),
            domain_type: "application".into(),
            application_id: Some("app".into()),
            ..Default::default()
        };
        let v = serde_json::to_value(&input).unwrap();
        assert!(v["customEntrypoint"].is_null());
        assert!(v.get("domainId").is_none());
        assert_eq!(v["applicationId"], "app");
    }
}
