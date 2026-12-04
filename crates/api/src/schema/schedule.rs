//! `packages/server/src/db/schema/schedule.ts` (co `with` de `schedule.list`).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// `scheduleType`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleType {
    Application,
    Compose,
    Server,
    DokployServer,
}

impl ScheduleType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Application => "application",
            Self::Compose => "compose",
            Self::Server => "server",
            Self::DokployServer => "dokploy-server",
        }
    }

    /// Os de host (`server`, `dokploy-server`) executan un script; os de servizo, un comando.
    pub fn is_host(self) -> bool {
        matches!(self, Self::Server | Self::DokployServer)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub schedule_id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    pub cron_expression: String,
    #[serde(default)]
    pub service_name: Option<String>,
    #[serde(default)]
    pub shell_type: String,
    #[serde(default)]
    pub schedule_type: String,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub script: Option<String>,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub timezone: Option<String>,
    #[serde(default)]
    pub server_id: Option<String>,
    #[serde(default)]
    pub application: Option<ScheduleService>,
    #[serde(default)]
    pub compose: Option<ScheduleService>,
    #[serde(default)]
    pub deployments: Vec<ScheduleDeployment>,
}

impl Schedule {
    pub fn is_host(&self) -> bool {
        self.schedule_type == "server" || self.schedule_type == "dokploy-server"
    }

    /// `schedule.serverId || application?.serverId || compose?.serverId`
    pub fn effective_server_id(&self) -> Option<String> {
        self.server_id
            .clone()
            .or_else(|| self.application.as_ref().and_then(|a| a.server_id.clone()))
            .or_else(|| self.compose.as_ref().and_then(|c| c.server_id.clone()))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleService {
    #[serde(default)]
    pub server_id: Option<String>,
}

/// Fila de `deployment` dun schedule (`deployments` en `schedule.list`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleDeployment {
    pub deployment_id: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub log_path: Option<String>,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub started_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub finished_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub error_message: Option<String>,
}

/// Entrada de `schedule.create` / `schedule.update` (`createScheduleSchema`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schedule_id: Option<String>,
    pub name: String,
    pub description: String,
    pub cron_expression: String,
    pub shell_type: String,
    pub command: String,
    pub enabled: bool,
    pub service_name: String,
    pub schedule_type: String,
    pub script: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub application_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compose_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_id: Option<String>,
}

/// Saída de `schedule.runManually`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunResult {
    pub status: Option<String>,
    #[serde(default)]
    pub deployment_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_schedule_list() {
        let json = r#"[{
            "scheduleId": "s1", "name": "Upgrade", "description": null, "cronExpression": "0 4 * * 6",
            "appName": "schedule-x", "serviceName": "", "shellType": "bash", "scheduleType": "dokploy-server",
            "command": "", "script": "apt update", "applicationId": null, "composeId": null, "serverId": null,
            "enabled": true, "timezone": null, "createdAt": "2025-09-30T16:21:12.195Z",
            "application": null, "server": null, "compose": null,
            "deployments": [{
                "deploymentId": "d1", "title": "Schedule", "description": "Schedule", "status": "done",
                "logPath": "/etc/dokploy/schedules/x.log", "pid": "88826",
                "createdAt": "2026-11-28T04:00:00.079Z", "startedAt": "2026-11-28T04:00:00.079Z",
                "finishedAt": "2026-11-28T04:00:15.087Z", "errorMessage": null
            }]
        }]"#;
        let list: Vec<Schedule> = serde_json::from_str(json).unwrap();
        let s = &list[0];
        assert!(s.is_host() && s.enabled);
        assert_eq!(s.effective_server_id(), None);
        let d = &s.deployments[0];
        assert_eq!((d.finished_at.unwrap() - d.started_at.unwrap()).num_seconds(), 15);
    }

    #[test]
    fn create_input_omits_missing_ids() {
        let input = ScheduleInput {
            schedule_id: None,
            name: "n".into(),
            description: String::new(),
            cron_expression: "* * * * *".into(),
            shell_type: "bash".into(),
            command: String::new(),
            enabled: true,
            service_name: String::new(),
            schedule_type: ScheduleType::DokployServer.as_str().into(),
            script: "echo".into(),
            timezone: None,
            application_id: None,
            compose_id: None,
            server_id: None,
        };
        let value = serde_json::to_value(&input).unwrap();
        assert!(value.get("scheduleId").is_none() && value.get("serverId").is_none());
        assert_eq!(value["scheduleType"], "dokploy-server");
    }
}
