//! ≈ `components/dashboard/settings/servers/security`: diálogo "Server Security" (Fail2ban,
//! portos expostos, SSH, actualizacións e actividade), aplicado no servidor por SSH.

pub mod activity_tab;
pub mod banned_ips;
pub mod exposed_ports_tab;
pub mod fail2ban_tab;
pub mod section_header;
pub mod session_actions;
pub mod show_server_security;
pub mod ssh_tab;
pub mod updates_tab;

use gpui_kit::*;

/// Estado dunha `useQuery(..., { retry: false })`: datos, erro e `isRefetching`.
pub struct Query<T> {
    pub data: Option<T>,
    pub error: Option<SharedString>,
    pub refetching: bool,
}

impl<T> Default for Query<T> {
    fn default() -> Self {
        Self {
            data: None,
            error: None,
            refetching: false,
        }
    }
}

impl<T> Query<T> {
    /// Garda o resultado dunha carga.
    pub fn set(&mut self, result: anyhow::Result<T>) {
        self.refetching = false;
        match result {
            Ok(data) => {
                self.data = Some(data);
                self.error = None;
            }
            Err(err) => self.error = Some(super::ui::message(&err)),
        }
    }
}
