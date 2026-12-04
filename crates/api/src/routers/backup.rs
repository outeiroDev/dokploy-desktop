//! `apps/dokploy/server/api/routers/backup.ts`

use crate::schema::volume_backup::BackupFile;
use crate::{Client, Result};

/// `backup.listBackupFiles({ destinationId, search, serverId })`: ata 100 ficheiros do bucket.
pub async fn list_backup_files(
    client: &Client,
    destination_id: &str,
    search: &str,
    server_id: Option<&str>,
) -> Result<Vec<BackupFile>> {
    let mut input = vec![("destinationId", destination_id), ("search", search)];
    input.push(("serverId", server_id.unwrap_or_default()));
    client.query_with("backup.listBackupFiles", &input).await
}
