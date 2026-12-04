//! ≈ `components/dashboard/application/general`: pestana "General" (despregue,
//! provedor do código e build type).

pub mod generic;
pub mod show;

use gpui_kit::*;

use crate::router::Route;

/// Monta a pestana para o servizo da ruta (`Route::Service { kind, service_id, .. }`).
pub fn tab(route: &Route, window: &mut Window, cx: &mut App) -> AnyView {
    let route = route.clone();
    cx.new(|cx| show::ShowGeneralApplication::new(route, window, cx)).into()
}
