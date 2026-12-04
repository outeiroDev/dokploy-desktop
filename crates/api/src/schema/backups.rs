//! `packages/server/src/db/schema/backups.ts`

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::schema::destination::Destination;
use crate::schema::schedule::ScheduleDeployment;

/// Unha fila de `backups` (con `destination` e `deployments`, como vén en `<db>.one`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub backup_id: String,
    #[serde(default)]
    pub schedule: String,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub database: String,
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub custom_name: Option<String>,
    #[serde(default)]
    pub service_name: Option<String>,
    #[serde(default)]
    pub destination_id: String,
    #[serde(default)]
    pub keep_latest_count: Option<i64>,
    #[serde(default)]
    pub include_encryption_key: Option<bool>,
    /// `database` | `compose`
    #[serde(default)]
    pub backup_type: String,
    /// `postgres` | `mariadb` | `mysql` | `mongo` | `libsql` | `web-server`
    #[serde(default)]
    pub database_type: String,
    #[serde(default)]
    pub compose_id: Option<String>,
    #[serde(default)]
    pub metadata: Option<Value>,
    #[serde(default)]
    pub destination: Option<Destination>,
    #[serde(default)]
    pub deployments: Vec<ScheduleDeployment>,
}

/// Entrada de `backup.create` (`apiCreateBackup`) e `backup.update` (`apiUpdateBackup`).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup_id: Option<String>,
    pub destination_id: String,
    pub prefix: String,
    pub custom_name: String,
    pub schedule: String,
    pub enabled: bool,
    pub include_encryption_key: bool,
    pub database: String,
    pub keep_latest_count: Option<i64>,
    pub database_type: String,
    pub service_name: Option<String>,
    pub backup_type: String,
    pub metadata: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub postgres_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mariadb_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mysql_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mongo_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub libsql_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compose_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
}

/// Entrada de `backup.restoreBackupWithLogs` (`apiRestoreBackup`).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreInput {
    pub database_id: String,
    pub database_type: String,
    pub backup_type: String,
    pub database_name: String,
    pub backup_file: String,
    pub destination_id: String,
    pub metadata: Value,
}

/// Elemento de `backup.listBackupFiles` (`rclone lsjson`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct BackupObject {
    pub path: String,
    #[serde(default)]
    pub size: i64,
    #[serde(default)]
    pub is_dir: bool,
    #[serde(default)]
    pub hashes: Option<Hashes>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Hashes {
    #[serde(default, rename = "MD5")]
    pub md5: Option<String>,
}

/// Elemento de `backup.listBackupFilesByBackupId`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct BackupFile {
    pub name: String,
    #[serde(default)]
    pub size: i64,
    #[serde(default)]
    pub mod_time: Option<String>,
}

/// Os `backups` dun servizo tal como veñen en `<db>.one` / `compose.one`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupsOwner {
    #[serde(default)]
    pub backups: Vec<Backup>,
    #[serde(default)]
    pub server_id: Option<String>,
}
