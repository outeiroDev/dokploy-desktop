//! `apps/dokploy/server/api/routers/proprietary/audit-log.ts`
//!
//! Vai pola ruta tRPC (superjson): `from`/`to` son `z.date()` e `limit`/`offset` números,
//! que a ruta REST (`GET` con parámetros de texto) non converte.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{Client, Result};

/// Fila de `audit_log` (`AuditLog` de `db/schema/audit-log.ts`).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AuditLog {
    pub id: String,
    pub organization_id: Option<String>,
    pub user_id: Option<String>,
    pub user_email: String,
    pub user_role: String,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<String>,
    pub resource_name: Option<String>,
    pub metadata: Option<String>,
    /// `createdAt` tal como o manda superjson (`Date.toISOString()`).
    pub created_at: String,
}

/// `auditLogFiltersSchema` (sen `userId`, que a UI non usa). `from`/`to` en ISO.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filters {
    pub user_email: Option<String>,
    pub resource_name: Option<String>,
    pub action: Option<String>,
    pub resource_type: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
}

impl Filters {
    /// `Object.values(filters).some((value) => value !== undefined)`
    pub fn any(&self) -> bool {
        [&self.user_email, &self.resource_name, &self.action, &self.resource_type, &self.from, &self.to]
            .iter()
            .any(|v| v.is_some())
    }

    /// Input (`json`) e `meta` de superjson cos campos `Date`.
    fn superjson(&self) -> (Map<String, Value>, Value) {
        let mut input = Map::new();
        let mut dates = Map::new();
        let fields = [
            ("userEmail", &self.user_email, false),
            ("resourceName", &self.resource_name, false),
            ("action", &self.action, false),
            ("resourceType", &self.resource_type, false),
            ("from", &self.from, true),
            ("to", &self.to, true),
        ];
        for (key, value, is_date) in fields {
            if let Some(v) = value {
                input.insert(key.into(), v.clone().into());
                if is_date {
                    dates.insert(key.into(), json!(["Date"]));
                }
            }
        }
        (input, json!({ "values": dates }))
    }
}

/// `auditLog.all`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Page {
    pub logs: Vec<AuditLog>,
    pub total: usize,
    pub export_limit: Option<usize>,
}

/// `auditLog.export`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Export {
    pub logs: Vec<AuditLog>,
    pub total: usize,
}

pub async fn all(client: &Client, filters: &Filters, limit: usize, offset: usize) -> Result<Page> {
    let (mut input, meta) = filters.superjson();
    input.insert("limit".into(), limit.into());
    input.insert("offset".into(), offset.into());
    client.trpc_query_meta("auditLog.all", &input, meta).await
}

pub async fn export(client: &Client, filters: &Filters) -> Result<Export> {
    let (input, meta) = filters.superjson();
    client.trpc_query_meta("auditLog.export", &input, meta).await
}

#[cfg(test)]
mod tests {
    use super::Filters;

    #[test]
    fn dates_go_in_meta() {
        let f = Filters {
            action: Some("create".into()),
            from: Some("2026-01-01T00:00:00.000Z".into()),
            ..Default::default()
        };
        let (input, meta) = f.superjson();
        assert_eq!(input["action"], "create");
        assert_eq!(meta["values"]["from"][0], "Date");
        assert!(meta["values"].get("action").is_none());
        assert!(f.any());
        assert!(!Filters::default().any());
    }
}
