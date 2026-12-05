//! `apps/dokploy/server/api/routers/organization.ts`
//!
//! `cancelInvitation` e `removeMember` (unlink en cloud) non están en tRPC: Dokploy chámaos
//! con `authClient.organization.*` (`POST /api/auth/organization/cancel-invitation` e
//! `/remove-member`), que better-auth só autentica por cookie de sesión. Coa API key non
//! se poden usar.

use serde_json::{Value, json};

use crate::schema::Organization;
use crate::schema::organization::Invitation;
use crate::{Client, Result};

pub async fn active(client: &Client) -> Result<Option<Organization>> {
    client.query("organization.active").await
}

/// `organization.all`: as organizacións das que o usuario é membro.
pub async fn all(client: &Client) -> Result<Vec<Organization>> {
    client.query("organization.all").await
}

/// `organization.inviteMember`: devolve a invitación creada (o seu `id` é o token).
pub async fn invite_member(client: &Client, email: &str, role: &str) -> Result<Invitation> {
    client
        .mutate("organization.inviteMember", &json!({ "email": email, "role": role }))
        .await
}

pub async fn all_invitations(client: &Client) -> Result<Vec<Invitation>> {
    client.query("organization.allInvitations").await
}

pub async fn remove_invitation(client: &Client, invitation_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("organization.removeInvitation", &json!({ "invitationId": invitation_id }))
        .await
        .map(drop)
}

pub async fn update_member_role(client: &Client, member_id: &str, role: &str) -> Result<()> {
    client
        .mutate::<_, Value>("organization.updateMemberRole", &json!({ "memberId": member_id, "role": role }))
        .await
        .map(drop)
}

pub async fn update_sensitive_action_verification(client: &Client, enabled: bool) -> Result<()> {
    client
        .mutate::<_, Value>("organization.updateSensitiveActionVerification", &json!({ "enabled": enabled }))
        .await
        .map(drop)
}
