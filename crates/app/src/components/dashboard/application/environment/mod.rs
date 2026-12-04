//! ≈ `components/dashboard/application/environment`: pestana "Environment".

pub mod secrets;
pub mod show;
pub mod show_environment;

use gpui_kit::*;

use crate::router::Route;

/// Monta a pestana para o servizo da ruta (`Route::Service { kind, service_id, .. }`).
/// Application usa `show.tsx`; o resto de tipos, `show-environment.tsx`.
pub fn tab(route: &Route, window: &mut Window, cx: &mut App) -> AnyView {
    let Route::Service { kind, service_id, .. } = route else {
        unreachable!("pestana de servizo")
    };
    match kind {
        dokploy_api::schema::ServiceKind::Application => {
            let id = service_id.clone();
            cx.new(|cx| show::ShowEnvironment::new(id, window, cx)).into()
        }
        kind => show_environment::view(*kind, service_id.clone(), window, cx),
    }
}
