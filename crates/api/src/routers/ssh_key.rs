//! `apps/dokploy/server/api/routers/ssh-key.ts`

use serde_json::{Value, json};

use crate::schema::application::SshKeyOption;
use crate::schema::ssh_key::{GeneratedSshKey, SshKey, SshKeyInput};
use crate::{Client, Result};

/// `sshKey.allForApps`
pub async fn all_for_apps(client: &Client) -> Result<Vec<SshKeyOption>> {
    client.query("sshKey.allForApps").await
}

/// `sshKey.all` (sen `privateKey`).
pub async fn all(client: &Client) -> Result<Vec<SshKey>> {
    client.query("sshKey.all").await
}

/// `sshKey.one`
pub async fn one(client: &Client, ssh_key_id: &str) -> Result<SshKey> {
    client.query_with("sshKey.one", &[("sshKeyId", ssh_key_id)]).await
}

/// `sshKey.create`
pub async fn create(client: &Client, input: &SshKeyInput) -> Result<()> {
    client.mutate::<_, Value>("sshKey.create", input).await.map(drop)
}

/// `sshKey.update`: só `name` e `description` (as chaves non se cambian).
pub async fn update(client: &Client, ssh_key_id: &str, name: &str, description: &str) -> Result<()> {
    client
        .mutate::<_, Value>(
            "sshKey.update",
            &json!({ "sshKeyId": ssh_key_id, "name": name, "description": description }),
        )
        .await
        .map(drop)
}

/// `sshKey.remove`
pub async fn remove(client: &Client, ssh_key_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("sshKey.remove", &json!({ "sshKeyId": ssh_key_id }))
        .await
        .map(drop)
}

/// `sshKey.generate` (`type`: `rsa` ou `ed25519`).
pub async fn generate(client: &Client, r#type: &str) -> Result<GeneratedSshKey> {
    client.mutate("sshKey.generate", &json!({ "type": r#type })).await
}
