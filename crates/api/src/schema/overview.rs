//! ≈ `packages/server/src/services/overview-shared.ts`: filas de `overview.services`,
//! `overview.backups` e `overview.domains`, e as súas ordenacións.

use std::cmp::Ordering;

use chrono::{DateTime, Utc};
use serde::Deserialize;

/// Datas ISO tal como as garda Dokploy (`text` en Postgres).
pub fn parse_date(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s).ok().map(|d| d.with_timezone(&Utc))
}

fn timestamp(s: &str) -> i64 {
    parse_date(s).map_or(0, |d| d.timestamp_millis())
}

/// Aproximación a `String.prototype.localeCompare` (sen distinguir maiúsculas).
fn locale_compare(a: &str, b: &str) -> Ordering {
    a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b))
}

/// `OverviewService`
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewService {
    pub id: String,
    /// `OverviewServiceType`: application, postgres, mysql, mariadb, mongo, redis, compose, libsql.
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub app_name: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    pub created_at: String,
    #[serde(default)]
    pub server_id: Option<String>,
    #[serde(default)]
    pub server_name: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    pub project_id: String,
    pub project_name: String,
    pub environment_id: String,
    pub environment_name: String,
    #[serde(default)]
    pub last_deploy_at: Option<String>,
}

/// `OverviewSortBy`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceSort {
    NameAsc,
    NameDesc,
    TypeAsc,
    TypeDesc,
    CreatedAtAsc,
    CreatedAtDesc,
    LastDeployAsc,
    LastDeployDesc,
}

/// `sortOverviewServices`
pub fn sort_services(services: &mut [OverviewService], sort: ServiceSort) {
    use ServiceSort::*;
    services.sort_by(|a, b| match sort {
        NameAsc => locale_compare(&a.name, &b.name),
        NameDesc => locale_compare(&b.name, &a.name),
        TypeAsc => locale_compare(&a.kind, &b.kind),
        TypeDesc => locale_compare(&b.kind, &a.kind),
        CreatedAtAsc => timestamp(&a.created_at).cmp(&timestamp(&b.created_at)),
        CreatedAtDesc => timestamp(&b.created_at).cmp(&timestamp(&a.created_at)),
        LastDeployAsc | LastDeployDesc => {
            // Os servizos sen despregue van sempre ao final.
            let a = a.last_deploy_at.as_deref().map(timestamp);
            let b = b.last_deploy_at.as_deref().map(timestamp);
            match (a, b) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) if sort == LastDeployDesc => b.cmp(&a),
                (Some(a), Some(b)) => a.cmp(&b),
            }
        }
    });
}

/// `DB_ENGINE_ICON_TYPES`
pub const DB_ENGINE_ICON_TYPES: [&str; 6] = ["postgres", "mariadb", "mysql", "mongo", "redis", "libsql"];

/// `getServiceOverviewIcon` / `getBackupOverviewIcon`
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverviewIcon {
    Db(String),
    Custom(String),
    /// `application` ou `compose`.
    Generic(String),
    WebServer,
}

pub fn service_icon(service: &OverviewService) -> OverviewIcon {
    if DB_ENGINE_ICON_TYPES.contains(&service.kind.as_str()) {
        return OverviewIcon::Db(service.kind.clone());
    }
    match service.icon.as_ref().filter(|i| !i.is_empty()) {
        Some(url) => OverviewIcon::Custom(url.clone()),
        None => OverviewIcon::Generic(service.kind.clone()),
    }
}

/// `OverviewBackup`
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewBackup {
    pub deployment_id: String,
    /// `backup` ou `volumeBackup`.
    pub kind: String,
    #[serde(default)]
    pub status: Option<String>,
    pub created_at: String,
    pub destination_id: String,
    pub destination_name: String,
    #[serde(default)]
    pub database_type: Option<String>,
    #[serde(default)]
    pub service_type: Option<String>,
    #[serde(default)]
    pub backup_type: Option<String>,
    pub service_name: String,
    #[serde(default)]
    pub service_owner_id: Option<String>,
    pub service_owner_type: String,
    #[serde(default)]
    pub server_id: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub environment_id: Option<String>,
}

pub fn backup_icon(row: &OverviewBackup) -> OverviewIcon {
    let engine = row.database_type.as_deref().or(row.service_type.as_deref());
    match engine {
        Some("web-server") => OverviewIcon::WebServer,
        Some(e) if DB_ENGINE_ICON_TYPES.contains(&e) => OverviewIcon::Db(e.to_string()),
        _ if row.service_owner_type == "compose" => OverviewIcon::Generic("compose".into()),
        _ => OverviewIcon::Generic("application".into()),
    }
}

/// `OverviewDomain`
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewDomain {
    pub domain_id: String,
    pub host: String,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub port: Option<i64>,
    #[serde(default)]
    pub custom_entrypoint: Option<String>,
    #[serde(default)]
    pub https: bool,
    #[serde(default)]
    pub certificate_type: String,
    pub created_at: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub domain_type: Option<String>,
    pub service_owner_id: String,
    pub service_owner_type: String,
    pub service_name: String,
    pub project_id: String,
    pub project_name: String,
    pub environment_id: String,
    pub environment_name: String,
}

/// `OverviewDomainSortBy`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomainSort {
    CreatedAtAsc,
    CreatedAtDesc,
    PortAsc,
    PortDesc,
}

/// `sortOverviewDomains`
pub fn sort_domains(domains: &mut [OverviewDomain], sort: DomainSort) {
    use DomainSort::*;
    domains.sort_by(|a, b| match sort {
        PortAsc | PortDesc => match (a.port, b.port) {
            // Sen porto ao final, sexa cal sexa a dirección.
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(a), Some(b)) if sort == PortAsc => a.cmp(&b),
            (Some(a), Some(b)) => b.cmp(&a),
        },
        CreatedAtAsc => timestamp(&a.created_at).cmp(&timestamp(&b.created_at)),
        CreatedAtDesc => timestamp(&b.created_at).cmp(&timestamp(&a.created_at)),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn svc(name: &str, last: Option<&str>) -> OverviewService {
        serde_json::from_value(serde_json::json!({
            "id": name, "type": "application", "name": name, "status": "done",
            "createdAt": "2026-01-01T00:00:00.000Z", "serverId": null, "serverName": null,
            "icon": null, "projectId": "p", "projectName": "P", "environmentId": "e",
            "environmentName": "E", "lastDeployAt": last
        }))
        .unwrap()
    }

    #[test]
    fn last_deploy_sorts_missing_last() {
        let mut list = vec![
            svc("a", None),
            svc("b", Some("2026-01-02T00:00:00.000Z")),
            svc("c", Some("2026-01-03T00:00:00.000Z")),
        ];
        sort_services(&mut list, ServiceSort::LastDeployDesc);
        assert_eq!(list.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["c", "b", "a"]);
        sort_services(&mut list, ServiceSort::LastDeployAsc);
        assert_eq!(list.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["b", "c", "a"]);
    }

    #[test]
    fn backup_icons() {
        let row: OverviewBackup = serde_json::from_value(serde_json::json!({
            "deploymentId": "d", "kind": "backup", "status": "done",
            "createdAt": "2026-12-04T00:00:00.276Z", "destinationId": "x", "destinationName": "DEPLOY",
            "databaseType": "web-server", "serviceType": null, "backupType": "database",
            "serviceName": "Dokploy Server", "serviceOwnerId": null, "serviceOwnerType": "web-server",
            "serverId": null, "projectId": null, "environmentId": null
        }))
        .unwrap();
        assert_eq!(backup_icon(&row), OverviewIcon::WebServer);
    }
}
