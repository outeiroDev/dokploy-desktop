//! As seis táboas de bases de datos de `packages/server/src/db/schema/`
//! (`postgres.ts`, `mysql.ts`, `mariadb.ts`, `mongo.ts`, `redis.ts`, `libsql.ts`) nun só tipo:
//! o que devolve `<router>.one`. Os campos que só ten algún motor van como `Option`.

use serde::Deserialize;

use crate::schema::backups::Backup;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Database {
    pub name: String,
    pub app_name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub application_status: Option<String>,
    #[serde(default)]
    pub database_name: Option<String>,
    #[serde(default)]
    pub database_user: Option<String>,
    #[serde(default)]
    pub database_password: Option<String>,
    /// mysql / mariadb
    #[serde(default)]
    pub database_root_password: Option<String>,
    #[serde(default)]
    pub docker_image: String,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub args: Option<Vec<String>>,
    #[serde(default)]
    pub external_port: Option<u16>,
    /// libsql
    #[serde(default, rename = "externalGRPCPort")]
    pub external_grpc_port: Option<u16>,
    /// libsql
    #[serde(default)]
    pub external_admin_port: Option<u16>,
    /// libsql: `primary` | `replica`
    #[serde(default)]
    pub sqld_node: Option<String>,
    /// libsql
    #[serde(default)]
    pub enable_namespaces: Option<bool>,
    /// mongo
    #[serde(default)]
    pub replica_sets: Option<bool>,
    #[serde(default)]
    pub server_id: Option<String>,
    #[serde(default)]
    pub server: Option<DatabaseServer>,
    #[serde(default)]
    pub mounts: Vec<Mount>,
    /// Redis non ten backups.
    #[serde(default)]
    pub backups: Vec<Backup>,
}

/// `server` (o servidor remoto onde corre, se non é o de Dokploy).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseServer {
    pub name: String,
    #[serde(default)]
    pub ip_address: String,
    /// `active` | `inactive`
    #[serde(default)]
    pub server_status: Option<String>,
}

/// `mounts` (só o que usa o aviso de `ShowCustomCommand`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mount {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub mount_path: String,
}
