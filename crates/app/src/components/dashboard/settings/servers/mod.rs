//! ≈ `components/dashboard/settings/servers`: páxina "Remote Servers" (`ShowServers`) e os
//! diálogos de cada servidor (crear/editar, setup, seguridade, accións, borrar...).
//!
//! `welcome-stripe/` non se porta: só aparece en Dokploy Cloud tras pagar.

pub mod actions;
pub mod connect_server;
pub mod delete_server_modal;
pub mod edit_script;
pub mod gpu_support;
pub mod gpu_support_modal;
pub mod handle_servers;
pub mod security;
pub mod server_services_list;
pub mod setup_monitoring;
pub mod setup_server;
pub mod show_monitoring_modal;
pub mod show_servers;
pub mod ui;
pub mod validate_server;

use std::rc::Rc;

use gpui_kit::*;

/// Callback tras un cambio (o `utils.server.all.invalidate()` de Dokploy).
pub type OnChange = Rc<dyn Fn(&mut Window, &mut App)>;
