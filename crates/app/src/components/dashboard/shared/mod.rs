//! ≈ `apps/dokploy/src/components/dashboard/shared`: compoñentes comúns das bases de datos
//! (`show-database-advanced-settings`, `rebuild-database`, `transfer-service`) e as versións
//! xenéricas dos compoñentes que Dokploy repite en cada `components/dashboard/<db>/`.
//!
//! Tamén leva primitivas propias desta feature que en Dokploy están en `components/shared/`
//! (`drawer-logs`, `toggle-visibility-input`, `update-database-password`) e o
//! `DeleteService` de `compose/delete-service.tsx` para as bases de datos.

pub mod combobox;
pub mod database;
pub mod delete_service;
pub mod drawer_logs;
pub mod form;
pub mod rebuild_database;
pub mod select_field;
pub mod show_database_advanced_settings;
pub mod show_external_credentials;
pub mod show_general;
pub mod show_internal_credentials;
pub mod transfer_service;
/// Variante de app-core (logs con `LogList`); unificar con `transfer_service`.
pub mod transfer_service_core;
pub mod update_database;
pub mod update_database_password;

use gpui_kit::*;

use crate::router::Route;

/// Pestana Advanced (`<ShowDatabaseAdvancedSettings id type />`) do servizo da ruta.
pub fn tab(route: &Route, window: &mut Window, cx: &mut App) -> AnyView {
    let Route::Service { kind, service_id, .. } = route else {
        unreachable!("a pestana Advanced só existe en rutas de servizo")
    };
    show_database_advanced_settings::view(*kind, service_id, window, cx)
}
