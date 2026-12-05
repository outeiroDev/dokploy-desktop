//! ≈ `components/dashboard/settings/web-server`.
//!
//! De momento só os terminais (os usan as páxinas de servizos e de servidores):
//! - [`docker_terminal_modal::open`]: terminal dun contedor do servizo (`appName`).
//! - [`terminal_modal::open`]: terminal SSH dun servidor (`None` = o de Dokploy, `local`).

pub mod docker_terminal_modal;
pub mod local_server_config;
pub mod terminal;
pub mod terminal_modal;
