//! `packages/server/src/db/schema/notification.ts`: a táboa `notification` e as
//! dos provedores (`slack`, `telegram`...), que chegan como relación dentro da fila.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// `notificationType` (o `pgEnum`), na mesma orde.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NotificationType {
    Slack,
    Telegram,
    Discord,
    Email,
    Resend,
    Gotify,
    Ntfy,
    Mattermost,
    Pushover,
    Custom,
    Lark,
    Teams,
}

impl NotificationType {
    /// Valor do enum, que tamén é o nome da relación (`notification.slack`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Slack => "slack",
            Self::Telegram => "telegram",
            Self::Discord => "discord",
            Self::Email => "email",
            Self::Resend => "resend",
            Self::Gotify => "gotify",
            Self::Ntfy => "ntfy",
            Self::Mattermost => "mattermost",
            Self::Pushover => "pushover",
            Self::Custom => "custom",
            Self::Lark => "lark",
            Self::Teams => "teams",
        }
    }

    /// Sufixo das procedures: `create<Slack>`, `update<Slack>`, `test<Slack>Connection`.
    pub fn procedure(self) -> &'static str {
        match self {
            Self::Slack => "Slack",
            Self::Telegram => "Telegram",
            Self::Discord => "Discord",
            Self::Email => "Email",
            Self::Resend => "Resend",
            Self::Gotify => "Gotify",
            Self::Ntfy => "Ntfy",
            Self::Mattermost => "Mattermost",
            Self::Pushover => "Pushover",
            Self::Custom => "Custom",
            Self::Lark => "Lark",
            Self::Teams => "Teams",
        }
    }

    /// Columna `<tipo>Id` de `notification` (e clave primaria da táboa do provedor).
    pub fn id_field(self) -> String {
        format!("{}Id", self.as_str())
    }
}

/// Os eventos que disparan a notificación (columnas booleanas de `notification`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Events {
    pub app_deploy: bool,
    pub app_build_error: bool,
    pub database_backup: bool,
    pub dokploy_backup: bool,
    pub volume_backup: bool,
    pub dokploy_restart: bool,
    pub docker_cleanup: bool,
    pub server_threshold: bool,
}

/// Fila de `notification.all` / `notification.one` (coas relacións dos provedores).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Notification {
    pub notification_id: String,
    pub name: String,
    pub notification_type: NotificationType,
    #[serde(flatten)]
    pub events: Events,
    /// O resto da fila: os `<tipo>Id` e as relacións (`slack: { webhookUrl, ... }`).
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl Notification {
    /// Os campos do provedor (`notification.slack`, `notification.email`...).
    pub fn provider(&self) -> Option<&Map<String, Value>> {
        self.rest.get(self.notification_type.as_str()).and_then(Value::as_object)
    }

    /// `notification.<tipo>Id`
    pub fn provider_id(&self) -> Option<&str> {
        self.rest
            .get(&self.notification_type.id_field())
            .and_then(Value::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_row_with_provider_relation() {
        let row = serde_json::json!({
            "notificationId": "n1",
            "name": "Ops",
            "appDeploy": true,
            "dockerCleanup": true,
            "notificationType": "email",
            "emailId": "e1",
            "slack": null,
            "email": { "emailId": "e1", "smtpPort": 587, "toAddresses": ["a@b.c"] }
        });
        let n: Notification = serde_json::from_value(row).unwrap();
        assert_eq!(n.notification_type, NotificationType::Email);
        assert!(n.events.app_deploy && n.events.docker_cleanup && !n.events.app_build_error);
        assert_eq!(n.provider_id(), Some("e1"));
        assert_eq!(n.provider().unwrap()["smtpPort"], 587);
        assert_eq!(NotificationType::Teams.id_field(), "teamsId");
    }
}
