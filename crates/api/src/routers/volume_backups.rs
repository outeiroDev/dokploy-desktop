//! `apps/dokploy/server/api/routers/volume-backups.ts`

use serde_json::{Value, json};

use crate::schema::volume_backups::{VolumeBackup, VolumeBackupInput};
use crate::{Client, Result};

/// `volumeBackups.list({ id, volumeBackupType })`
pub async fn list(client: &Client, id: &str, volume_backup_type: &str) -> Result<Vec<VolumeBackup>> {
    client
        .query_with("volumeBackups.list", &[("id", id), ("volumeBackupType", volume_backup_type)])
        .await
}

pub async fn one(client: &Client, volume_backup_id: &str) -> Result<VolumeBackup> {
    client
        .query_with("volumeBackups.one", &[("volumeBackupId", volume_backup_id)])
        .await
}

pub async fn create(client: &Client, input: &VolumeBackupInput) -> Result<()> {
    client.mutate::<_, Value>("volumeBackups.create", input).await.map(drop)
}

pub async fn update(client: &Client, input: &VolumeBackupInput) -> Result<()> {
    client.mutate::<_, Value>("volumeBackups.update", input).await.map(drop)
}

pub async fn delete(client: &Client, volume_backup_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("volumeBackups.delete", &json!({ "volumeBackupId": volume_backup_id }))
        .await
        .map(drop)
}

pub async fn run_manually(client: &Client, volume_backup_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("volumeBackups.runManually", &json!({ "volumeBackupId": volume_backup_id }))
        .await
        .map(drop)
}

/// `volumeBackups.restoreVolumeBackupWithLogs` (subscription): restaura `backup_file_name`
/// no volume e envía cada liña de log por `tx`.
#[allow(clippy::too_many_arguments)]
pub async fn restore_volume_backup_with_logs(
    client: &Client,
    id: &str,
    service_type: &str,
    server_id: Option<&str>,
    destination_id: &str,
    volume_name: &str,
    backup_file_name: &str,
    tx: futures::channel::mpsc::UnboundedSender<String>,
) -> Result<()> {
    let mut input = json!({
        "id": id,
        "serviceType": service_type,
        "destinationId": destination_id,
        "volumeName": volume_name,
        "backupFileName": backup_file_name,
    });
    if let Some(server_id) = server_id {
        input["serverId"] = server_id.into();
    }
    crate::wss::drawer_logs::subscribe(client, "volumeBackups.restoreVolumeBackupWithLogs", &input, tx).await
}
