//! ≈ `components/dashboard/application/preview-deployments`: pestana "Preview Deployments".

pub mod add_preview_domain;
pub mod show_preview_deployments;
pub mod show_preview_settings;

use gpui_kit::*;

use crate::router::Route;

/// Monta a pestana para o servizo da ruta (`Route::Service { kind, service_id, .. }`).
pub fn tab(route: &Route, _: &mut Window, cx: &mut App) -> AnyView {
    let Route::Service { service_id, .. } = route else {
        unreachable!("pestana de servizo")
    };
    let id = service_id.clone();
    cx.new(|cx| show_preview_deployments::ShowPreviewDeployments::new(id, cx)).into()
}
