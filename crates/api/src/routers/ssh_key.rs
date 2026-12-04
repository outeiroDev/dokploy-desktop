//! `apps/dokploy/server/api/routers/ssh-key.ts`

use crate::schema::application::SshKeyOption;
use crate::{Client, Result};

/// `sshKey.allForApps`
pub async fn all_for_apps(client: &Client) -> Result<Vec<SshKeyOption>> {
    client.query("sshKey.allForApps").await
}
