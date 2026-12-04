//! ≈ `components/dashboard/application/patches`: a pestana "Patches" (application e compose).

pub mod create_file_dialog;
pub mod edit_patch_dialog;
pub mod patch_editor;
pub mod show_patches;

use dokploy_api::schema::ServiceKind;
use gpui_kit::*;

use crate::router::Route;

/// Monta a pestana "Patches" para o servizo da ruta (`Route::Service { kind, service_id, .. }`):
/// `<ShowPatches id type="application" | "compose" />`.
pub fn tab(route: &Route, _window: &mut Window, cx: &mut App) -> AnyView {
    let Route::Service { kind, service_id, .. } = route else {
        unreachable!("a pestana Patches só se monta en rutas de servizo")
    };
    let r#type = match kind {
        ServiceKind::Compose => "compose",
        _ => "application",
    };
    let target = show_patches::Target {
        id: service_id.clone(),
        r#type,
    };
    cx.new(|cx| show_patches::ShowPatches::new(target, cx)).into()
}
