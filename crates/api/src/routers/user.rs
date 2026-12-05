//! `apps/dokploy/server/api/routers/user.ts`

use serde_json::Value;

use crate::schema::{Member, Permissions};
use crate::{Client, Result};

pub async fn get(client: &Client) -> Result<Member> {
    client.query("user.get").await
}

pub async fn get_permissions(client: &Client) -> Result<Permissions> {
    client.query("user.getPermissions").await
}

pub async fn get_invitations(client: &Client) -> Result<Vec<Value>> {
    client.query("user.getInvitations").await
}

/// `user.getMetricsToken`: IP do servidor e configuración de métricas (monitorización paga).
pub async fn get_metrics_token(client: &Client) -> Result<Value> {
    client.query("user.getMetricsToken").await
}

/// `user.getContainerMetrics`: métricas do servizo de monitorización (de pago).
pub async fn get_container_metrics(
    client: &Client,
    url: &str,
    token: &str,
    app_name: &str,
    data_points: &str,
) -> Result<Vec<crate::schema::monitoring::ContainerMetric>> {
    client
        .query_with(
            "user.getContainerMetrics",
            &[("url", url), ("token", token), ("appName", app_name), ("dataPoints", data_points)],
        )
        .await
}

/// `user.getBookmarkedTemplates`: ids dos templates marcados.
pub async fn get_bookmarked_templates(client: &Client) -> Result<Vec<String>> {
    let value: Value = client.query("user.getBookmarkedTemplates").await?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct TemplateId<'a> {
    template_id: &'a str,
}

/// `user.toggleTemplateBookmark`: devolve se queda marcado.
pub async fn toggle_template_bookmark(client: &Client, template_id: &str) -> Result<bool> {
    let value: Value = client
        .mutate("user.toggleTemplateBookmark", &TemplateId { template_id })
        .await?;
    Ok(value.get("isBookmarked").and_then(Value::as_bool).unwrap_or(false))
}

/// `user.getBackups`: o usuario cos backups do servidor web (`databaseType: "web-server"`).
pub async fn get_backups(client: &Client) -> Result<crate::schema::backups::BackupsOwner> {
    client.query("user.getBackups").await
}
