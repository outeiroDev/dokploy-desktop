//! ≈ `components/dashboard/compose/general`: pestana "General" do compose (despregue,
//! provedor do código e editor do `docker-compose.yml`).

pub mod actions;
pub mod compose_file_editor;
pub mod generic;
pub mod show;
pub mod show_converted_compose;

use gpui_kit::*;

use crate::router::Route;

/// Monta a pestana para o servizo da ruta (`Route::Service { kind, service_id, .. }`).
pub fn tab(route: &Route, window: &mut Window, cx: &mut App) -> AnyView {
    let route = route.clone();
    cx.new(|cx| show::ShowGeneralCompose::new(route, window, cx)).into()
}
