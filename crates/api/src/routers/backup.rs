//! `apps/dokploy/server/api/routers/backup.ts`

use futures::channel::mpsc::UnboundedSender;
use serde_json::{Value, json};

use crate::schema::ServiceKind;
use crate::schema::backups::{Backup, BackupFile, BackupInput, BackupObject, BackupsOwner, RestoreInput};
use crate::{Client, Result};

/// `<db>.one` ou `compose.one` só cos `backups` (o que le `ShowBackups`).
pub async fn by_service(client: &Client, kind: ServiceKind, id: &str) -> Result<BackupsOwner> {
    client
        .query_with(&format!("{}.one", kind.router()), &[(kind.id_field(), id)])
        .await
}

pub async fn one(client: &Client, backup_id: &str) -> Result<Backup> {
    client.query_with("backup.one", &[("backupId", backup_id)]).await
}

pub async fn create(client: &Client, input: &BackupInput) -> Result<()> {
    client.mutate::<_, Value>("backup.create", input).await.map(drop)
}

pub async fn update(client: &Client, input: &BackupInput) -> Result<()> {
    client.mutate::<_, Value>("backup.update", input).await.map(drop)
}

pub async fn remove(client: &Client, backup_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("backup.remove", &json!({ "backupId": backup_id }))
        .await
        .map(drop)
}

/// `backup.manualBackup<Tipo>`: `kind` é o `databaseType` (`postgres`, `mysql`, `mariadb`,
/// `mongo`, `libsql`, `web-server`) ou `compose`.
pub async fn manual_backup(client: &Client, kind: &str, backup_id: &str) -> Result<()> {
    let procedure = match kind {
        "postgres" => "backup.manualBackupPostgres",
        "mysql" => "backup.manualBackupMySql",
        "mariadb" => "backup.manualBackupMariadb",
        "mongo" => "backup.manualBackupMongo",
        "libsql" => "backup.manualBackupLibsql",
        "compose" => "backup.manualBackupCompose",
        "web-server" => "backup.manualBackupWebServer",
        other => return Err(crate::Error::Ws(format!("tipo de backup descoñecido: {other}"))),
    };
    client
        .mutate::<_, Value>(procedure, &json!({ "backupId": backup_id }))
        .await
        .map(drop)
}

/// `backup.listBackupFiles`: obxectos do destino que coinciden coa busca (máx. 100).
pub async fn list_backup_files(
    client: &Client,
    destination_id: &str,
    search: &str,
    server_id: Option<&str>,
) -> Result<Vec<BackupObject>> {
    client
        .query_with(
            "backup.listBackupFiles",
            &[
                ("destinationId", destination_id),
                ("search", search),
                ("serverId", server_id.unwrap_or_default()),
            ],
        )
        .await
}

/// `backup.listBackupFilesByBackupId`: ficheiros gardados por un backup, do máis novo ao máis vello.
pub async fn list_backup_files_by_backup_id(client: &Client, backup_id: &str) -> Result<Vec<BackupFile>> {
    client
        .query_with("backup.listBackupFilesByBackupId", &[("backupId", backup_id)])
        .await
}

/// `backup.getDownloadUrl`: URL firmada (15 min) para descargar un ficheiro.
pub async fn get_download_url(client: &Client, backup_id: &str, file_name: &str) -> Result<String> {
    let value: Value = client
        .mutate("backup.getDownloadUrl", &json!({ "backupId": backup_id, "fileName": file_name }))
        .await?;
    Ok(value.get("url").and_then(Value::as_str).unwrap_or_default().to_string())
}

/// `backup.restoreBackupWithLogs` (subscription por `/drawer-logs`).
pub async fn restore_backup_with_logs(client: &Client, input: &RestoreInput, tx: UnboundedSender<String>) -> Result<()> {
    let input = serde_json::to_value(input)?;
    crate::wss::drawer_logs::subscribe(client, "backup.restoreBackupWithLogs", &input, tx).await
}

/// `backup.listBackupFiles` coa forma que usa a restauración de volume backups.
pub async fn list_volume_backup_files(
    client: &Client,
    destination_id: &str,
    search: &str,
    server_id: Option<&str>,
) -> Result<Vec<crate::schema::volume_backup::BackupFile>> {
    let mut input = vec![("destinationId", destination_id), ("search", search)];
    input.push(("serverId", server_id.unwrap_or_default()));
    client.query_with("backup.listBackupFiles", &input).await
}
