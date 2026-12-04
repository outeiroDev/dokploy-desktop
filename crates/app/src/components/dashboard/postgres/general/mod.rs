//! ≈ `apps/dokploy/src/components/dashboard/postgres/general/`: a pestana General
//! (`ShowGeneralPostgres` + credenciais internas e externas).

use gpui_kit::*;

use crate::router::Route;

/// Monta a pestana General para o servizo da ruta (`Route::Service { kind, service_id, .. }`).
pub fn tab(route: &Route, window: &mut Window, cx: &mut App) -> AnyView {
    let Route::Service { kind, service_id, .. } = route else {
        unreachable!("a pestana General só existe en rutas de servizo")
    };
    crate::components::dashboard::shared::show_general::general_tab(*kind, service_id, window, cx)
}
