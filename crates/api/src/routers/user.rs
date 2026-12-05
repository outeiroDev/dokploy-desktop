//! `apps/dokploy/server/api/routers/user.ts`

use serde::Serialize;
use serde_json::Value;

use crate::schema::user::{CreatedApiKey, MemberPermissions, SessionRow};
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

#[derive(Serialize)]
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

// --- Settings: Profile, Users, Sessions ---

/// `user.all`: os membros da organización activa co usuario dentro.
pub async fn all(client: &Client) -> Result<Vec<Member>> {
    client.query("user.all").await
}

/// `user.one`: capacidades e accesos dun membro.
pub async fn one(client: &Client, user_id: &str) -> Result<MemberPermissions> {
    client.query_with("user.one", &[("userId", user_id)]).await
}

/// Input de `user.update` (`apiUpdateUser`): os campos `None` non se envían.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateUser {
    pub email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_password: Option<String>,
    pub image: String,
    pub allow_impersonation: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_name: Option<String>,
}

pub async fn update(client: &Client, input: &UpdateUser) -> Result<()> {
    client.mutate::<_, Value>("user.update", input).await.map(drop)
}

/// `user.listSessions`: as propias (ou as de toda a organización se es owner).
pub async fn list_sessions(client: &Client) -> Result<Vec<SessionRow>> {
    client.query("user.listSessions").await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionId<'a> {
    session_id: &'a str,
}

pub async fn revoke_session(client: &Client, session_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("user.revokeSession", &SessionId { session_id })
        .await
        .map(drop)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UserId<'a> {
    user_id: &'a str,
}

/// `user.remove`: en self-hosted borra o usuario enteiro (en cloud non fai nada).
pub async fn remove(client: &Client, user_id: &str) -> Result<()> {
    client.mutate::<_, Value>("user.remove", &UserId { user_id }).await.map(drop)
}

pub async fn has_password(client: &Client) -> Result<bool> {
    client.query("user.hasPassword").await
}

#[derive(Serialize)]
struct DeletionCodeInput<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    password: Option<&'a str>,
}

/// `user.requestAccountDeletionCode`: devolve os minutos que dura o código.
pub async fn request_account_deletion_code(client: &Client, password: Option<&str>) -> Result<u32> {
    let value: Value = client
        .mutate("user.requestAccountDeletionCode", &DeletionCodeInput { password })
        .await?;
    Ok(value.get("expiresInMinutes").and_then(Value::as_u64).unwrap_or(10) as u32)
}

pub async fn delete_account(client: &Client, code: &str) -> Result<()> {
    client
        .mutate::<_, Value>("user.deleteAccount", &serde_json::json!({ "code": code }))
        .await
        .map(drop)
}

/// Input de `user.assignPermissions` (`apiAssignPermissions`): `id` é o `userId`.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssignPermissions {
    pub id: String,
    pub accessed_projects: Vec<String>,
    pub accessed_environments: Vec<String>,
    pub accessed_services: Vec<String>,
    pub accessed_git_providers: Vec<String>,
    pub accessed_servers: Vec<String>,
    pub can_create_projects: bool,
    pub can_create_services: bool,
    pub can_delete_projects: bool,
    pub can_delete_services: bool,
    pub can_delete_environments: bool,
    pub can_access_to_traefik_files: bool,
    pub can_access_to_docker: bool,
    #[serde(rename = "canAccessToAPI")]
    pub can_access_to_api: bool,
    #[serde(rename = "canAccessToSSHKeys")]
    pub can_access_to_ssh_keys: bool,
    pub can_access_to_git_providers: bool,
    pub can_create_environments: bool,
}

pub async fn assign_permissions(client: &Client, input: &AssignPermissions) -> Result<()> {
    client.mutate::<_, Value>("user.assignPermissions", input).await.map(drop)
}

pub async fn delete_api_key(client: &Client, api_key_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("user.deleteApiKey", &serde_json::json!({ "apiKeyId": api_key_id }))
        .await
        .map(drop)
}

/// `metadata` de `apiCreateApiKey`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyMetadata {
    pub organization_id: String,
}

/// Input de `user.createApiKey` (`apiCreateApiKey`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateApiKey {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prefix: Option<String>,
    /// Segundos.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_in: Option<u64>,
    pub metadata: ApiKeyMetadata,
    pub rate_limit_enabled: bool,
    /// Milisegundos.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate_limit_time_window: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate_limit_max: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refill_amount: Option<u64>,
    /// Milisegundos.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refill_interval: Option<u64>,
}

/// `user.createApiKey`: a resposta leva o segredo (`key`) unha única vez.
pub async fn create_api_key(client: &Client, input: &CreateApiKey) -> Result<CreatedApiKey> {
    client.mutate("user.createApiKey", input).await
}

/// `user.createUserWithCredentials` (só self-hosted).
pub async fn create_user_with_credentials(client: &Client, email: &str, password: &str, role: &str) -> Result<()> {
    client
        .mutate::<_, Value>(
            "user.createUserWithCredentials",
            &serde_json::json!({ "email": email, "password": password, "role": role }),
        )
        .await
        .map(drop)
}

/// `user.sendInvitation`: manda o email da invitación co provedor escollido.
pub async fn send_invitation(client: &Client, invitation_id: &str, notification_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>(
            "user.sendInvitation",
            &serde_json::json!({ "invitationId": invitation_id, "notificationId": notification_id }),
        )
        .await
        .map(drop)
}
