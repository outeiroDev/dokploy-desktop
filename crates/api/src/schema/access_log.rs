//! Access log de Traefik (páxina Requests): `packages/server/src/utils/access-log/types.ts`,
//! `apiReadStatsLogs` (`db/schema/user.ts`) e as saídas de `settings.readStats*`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// `dateRange` (ISO 8601). Os campos `None` omítense: zod `.optional()` non acepta `null`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct DateRange {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub page_index: usize,
    pub page_size: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sort {
    pub id: String,
    pub desc: bool,
}

/// `apiReadStatsLogs`
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsLogsInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<Page>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sort: Option<Sort>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date_range: Option<DateRange>,
}

/// `settings.readStatsLogs`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsLogs {
    #[serde(default)]
    pub data: Vec<LogEntry>,
    #[serde(default)]
    pub total_count: usize,
}

/// Unha liña do access log. Gárdase o obxecto JSON enteiro (na súa orde) porque
/// o detalle amosa todas as claves, como `Object.entries` en Dokploy.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct LogEntry(pub Map<String, Value>);

impl LogEntry {
    pub fn str(&self, key: &str) -> &str {
        self.0.get(key).and_then(Value::as_str).unwrap_or("")
    }

    pub fn num(&self, key: &str) -> f64 {
        self.0.get(key).and_then(Value::as_f64).unwrap_or(0.)
    }

    pub fn start_utc(&self) -> Option<DateTime<Utc>> {
        DateTime::parse_from_rfc3339(self.str("StartUTC"))
            .ok()
            .map(|d| d.with_timezone(&Utc))
    }
}

/// `settings.readStats`: peticións agrupadas por hora (`2026-12-04T16:00:00Z`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct HourlyData {
    pub hour: String,
    pub count: u64,
}

/// `settings.getLogCleanupStatus`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogCleanupStatus {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub cron_expression: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_omits_none() {
        let input = StatsLogsInput {
            page: Some(Page {
                page_index: 0,
                page_size: 10,
            }),
            date_range: Some(DateRange {
                start: Some("a".into()),
                end: None,
            }),
            ..Default::default()
        };
        assert_eq!(
            serde_json::to_string(&input).unwrap(),
            r#"{"page":{"pageIndex":0,"pageSize":10},"dateRange":{"start":"a"}}"#
        );
    }

    #[test]
    fn log_entry_keeps_order() {
        let e: LogEntry =
            serde_json::from_str(r#"{"ClientAddr":"1.2.3.4:5","Duration":1500,"StartUTC":"2026-12-04T16:00:00.5Z"}"#)
                .unwrap();
        let keys: Vec<_> = e.0.keys().cloned().collect();
        assert_eq!(keys, ["ClientAddr", "Duration", "StartUTC"]);
        assert_eq!(e.num("Duration"), 1500.);
        assert!(e.start_utc().is_some());
    }
}
