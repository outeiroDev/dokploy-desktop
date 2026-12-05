//! `apps/dokploy/server/api/routers/notification.ts`
//!
//! As procedures por provedor (`createSlack`, `updateSlack`, `testSlackConnection`...)
//! teñen todas a mesma forma: unha función por familia co `NotificationType`.

use serde_json::{Map, Value, json};

use crate::schema::notification::{Notification, NotificationType};
use crate::{Client, Result};

/// `notification.getEmailProviders`: os provedores `email`/`resend` (envío de invitacións).
pub async fn get_email_providers(client: &Client) -> Result<Vec<Value>> {
    client.query("notification.getEmailProviders").await
}

/// `notification.all`
pub async fn all(client: &Client) -> Result<Vec<Notification>> {
    client.query("notification.all").await
}

/// `notification.one`
pub async fn one(client: &Client, notification_id: &str) -> Result<Notification> {
    client
        .query_with("notification.one", &[("notificationId", notification_id)])
        .await
}

/// `notification.remove`
pub async fn remove(client: &Client, notification_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("notification.remove", &json!({ "notificationId": notification_id }))
        .await
        .map(drop)
}

/// `notification.create<Tipo>` (`apiCreate<Tipo>`: eventos, `name` e campos do provedor).
pub async fn create(client: &Client, kind: NotificationType, input: &Map<String, Value>) -> Result<()> {
    client
        .mutate::<_, Value>(&format!("notification.create{}", kind.procedure()), input)
        .await
        .map(drop)
}

/// `notification.update<Tipo>` (`apiUpdate<Tipo>`: o mesmo + `notificationId` e `<tipo>Id`).
pub async fn update(client: &Client, kind: NotificationType, input: &Map<String, Value>) -> Result<()> {
    client
        .mutate::<_, Value>(&format!("notification.update{}", kind.procedure()), input)
        .await
        .map(drop)
}

/// `notification.test<Tipo>Connection` (só os campos do provedor).
pub async fn test_connection(client: &Client, kind: NotificationType, input: &Map<String, Value>) -> Result<()> {
    client
        .mutate::<_, Value>(&format!("notification.test{}Connection", kind.procedure()), input)
        .await
        .map(drop)
}
