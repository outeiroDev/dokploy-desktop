//! ≈ `components/dashboard/settings/servers/show-monitoring-modal.tsx`: o diálogo coa
//! monitorización de pago do servidor (só Dokploy Cloud).
//!
//! Pendente: `ShowPaidMonitoring` de `monitoring/paid/servers` aínda non está portado; o
//! diálogo amosa de onde sacalo.

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use crate::components::shared::placeholder::pending_from;
use crate::globals::color;

/// `url`: `http://<ip>:<port>/metrics`; `token`: o de `metricsConfig.server`.
pub fn open(url: String, token: String, window: &mut Window, cx: &mut App) {
    let _ = token;
    window.open_dialog(cx, move |dialog, _, cx| {
        dialog.w(px(1280.)).child(
            div()
                .flex()
                .flex_col()
                .gap_4()
                .py_4()
                .w_full()
                .child(div().text_sm().text_color(color::muted_foreground()).child(url.clone()))
                .child(pending_from(&["dashboard/monitoring/paid/servers/show-paid-monitoring.tsx"], cx)),
        )
    });
}
