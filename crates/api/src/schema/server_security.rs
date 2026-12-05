//! Respostas de `apps/dokploy/server/api/routers/server-security.ts`
//! (`packages/server/src/services/server-security.ts`).

use serde::Deserialize;

/// `serverSecurity.fail2banStatus`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Fail2banStatus {
    pub installed: bool,
    pub active: bool,
    pub managed_by_dokploy: bool,
    pub config: Option<Fail2banConfig>,
    pub jails: Vec<Fail2banJail>,
    pub bans: Vec<Fail2banBan>,
    pub panel_ips: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Fail2banConfig {
    /// Segundos; `-1` = permanente.
    pub bantime: i64,
    pub findtime: i64,
    pub maxretry: i64,
    pub ignoreip: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Fail2banJail {
    pub name: String,
    pub currently_failed: i64,
    pub currently_banned: i64,
    pub total_banned: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Fail2banBan {
    pub ip: String,
    pub jail: String,
    pub banned_at: Option<String>,
    pub expires_at: Option<String>,
    pub permanent: bool,
}

/// `serverSecurity.exposedPorts`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ExposedPorts {
    pub ports: Vec<ExposedPort>,
    pub ufw: Option<Ufw>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ExposedPort {
    pub protocol: String,
    pub port: u32,
    pub addresses: Vec<String>,
    pub process: Option<String>,
    pub docker_name: Option<String>,
    pub label: Option<String>,
    /// `critical` / `high` / `medium` / `info`.
    pub risk: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Ufw {
    pub installed: bool,
    pub active: bool,
    pub default_incoming: Option<String>,
}

/// `serverSecurity.pendingUpdates`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PendingUpdates {
    pub supported: bool,
    pub reboot_required: bool,
    pub check_succeeded: bool,
    /// Milisegundos unix.
    pub lists_updated_at: Option<i64>,
    pub pending_security_updates: Vec<String>,
    pub reboot_required_by: Vec<String>,
}

/// `serverSecurity.sshSecurity`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SshSecurity {
    pub username: String,
    pub port: u32,
    pub settings: SshSettings,
    pub authorized_keys: Vec<AuthorizedKey>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SshSettings {
    pub password_authentication: bool,
    /// `yes` / `prohibit-password` / `no`.
    pub permit_root_login: String,
    pub max_auth_tries: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AuthorizedKey {
    pub line: i64,
    pub bits: i64,
    pub fingerprint: String,
    pub comment: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub used_by_dokploy: bool,
}

/// `serverSecurity.activity`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ServerActivity {
    pub active_sessions: Vec<ActiveSession>,
    pub recent_logins: Vec<RecentLogin>,
    pub failed_logins: Vec<FailedLoginSource>,
    pub failed_logins_total: i64,
    pub failed_logins_unique_ips: i64,
    /// `logFile` / `24h`.
    pub failed_logins_window: String,
    pub panel_ips: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ActiveSession {
    pub user: String,
    pub terminal: String,
    pub since: String,
    pub from: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RecentLogin {
    pub user: String,
    pub terminal: String,
    pub from: String,
    pub when: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct FailedLoginSource {
    pub ip: String,
    pub attempts: i64,
}
