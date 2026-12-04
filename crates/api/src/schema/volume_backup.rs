//! `packages/server/src/db/schema/volume-backups.ts` (+ `destination`, `mounts` e os
//! ficheiros de `backup.listBackupFiles` que usan os seus diálogos).

use serde::{Deserialize, Serialize};

/// Fila de `volumeBackups.list` / `volumeBackups.one`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VolumeBackup {
    pub volume_backup_id: String,
    pub name: String,
    pub volume_name: String,
    pub prefix: String,
    pub service_type: String,
    pub service_name: Option<String>,
    pub turn_off: bool,
    pub cron_expression: String,
    pub keep_latest_count: Option<u32>,
    pub enabled: Option<bool>,
    pub destination_id: String,
    pub application: Option<Owner>,
    pub postgres: Option<Owner>,
    pub mysql: Option<Owner>,
    pub mariadb: Option<Owner>,
    pub mongo: Option<Owner>,
    pub redis: Option<Owner>,
    pub compose: Option<Owner>,
    pub libsql: Option<Owner>,
}

impl VolumeBackup {
    /// `application?.serverId || postgres?.serverId || ... || compose?.serverId`
    pub fn server_id(&self) -> Option<String> {
        [
            &self.application,
            &self.postgres,
            &self.mysql,
            &self.mariadb,
            &self.mongo,
            &self.redis,
            &self.compose,
            &self.libsql,
        ]
        .into_iter()
        .flatten()
        .find_map(|o| o.server_id.clone().filter(|s| !s.is_empty()))
    }
}

/// O servizo dono (`with: { application: { columns: { serverId } } }`...).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Owner {
    pub server_id: Option<String>,
}

/// Entrada de `volumeBackups.create` / `volumeBackups.update`.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeBackupInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume_backup_id: Option<String>,
    pub name: String,
    pub cron_expression: String,
    pub volume_name: String,
    pub prefix: String,
    /// Baleiro = `undefined` (Dokploy non o manda).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep_latest_count: Option<u32>,
    pub turn_off: bool,
    pub enabled: bool,
    pub service_type: String,
    pub service_name: String,
    pub destination_id: String,
    /// `<serviceType>Id` (applicationId, composeId...): engádese aparte.
    #[serde(flatten)]
    pub owner: std::collections::BTreeMap<String, String>,
}

/// Elemento de `destination.all` (só o que usan os selectores).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Destination {
    pub destination_id: String,
    pub name: String,
    pub encryption_enabled: bool,
}

/// Volume de `mounts.allNamedByApplicationId` / `compose.loadMountsByService`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct NamedMount {
    #[serde(rename = "Name")]
    pub name: Option<String>,
}

/// Ficheiro de `rclone lsjson` (`backup.listBackupFiles`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct BackupFile {
    #[serde(rename = "Path")]
    pub path: String,
    #[serde(rename = "Size")]
    pub size: f64,
    #[serde(rename = "IsDir")]
    pub is_dir: bool,
    #[serde(rename = "Hashes")]
    pub hashes: Option<Hashes>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Hashes {
    #[serde(rename = "MD5")]
    pub md5: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_id_from_owner_and_flattened_input() {
        let json = r#"{"volumeBackupId":"v","name":"n","volumeName":"data","prefix":"","serviceType":"compose",
            "serviceName":"db","turnOff":false,"cronExpression":"0 0 * * *","keepLatestCount":null,
            "enabled":true,"destinationId":"d","application":null,"compose":{"composeId":"c","appName":"a","serverId":"s1"}}"#;
        let vb: VolumeBackup = serde_json::from_str(json).unwrap();
        assert_eq!(vb.server_id().as_deref(), Some("s1"));

        let mut input = VolumeBackupInput {
            name: "n".into(),
            service_type: "compose".into(),
            ..Default::default()
        };
        input.owner.insert("composeId".into(), "c".into());
        let v = serde_json::to_value(&input).unwrap();
        assert_eq!(v["composeId"], "c");
        assert!(v.get("keepLatestCount").is_none() && v.get("volumeBackupId").is_none());
    }
}
