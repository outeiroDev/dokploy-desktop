//! ≈ `components/dashboard/application/deployments/show-deployments-modal.tsx`:
//! `ShowDeployments` dentro dun diálogo (p.ex. os despregues dunha preview).

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use super::show_deployments::ShowDeployments;

pub fn open(id: String, kind: &'static str, server_id: Option<String>, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| ShowDeployments::new(id, kind, server_id, None, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w((window.viewport_size().width * 0.9).min(px(1280.)))
            .p_0()
            .child(
                div()
                    .id("deployments-modal")
                    .max_h(window.viewport_size().height * 0.85)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}
