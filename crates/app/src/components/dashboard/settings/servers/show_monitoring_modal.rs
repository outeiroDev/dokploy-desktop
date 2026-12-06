//! ≈ `components/dashboard/settings/servers/show-monitoring-modal.tsx`: o diálogo coa
//! monitorización de pago do servidor (só Dokploy Cloud).

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use crate::components::dashboard::monitoring::paid::servers::show_paid_monitoring::ShowPaidMonitoring;

/// `url`: `http://<ip>:<port>/metrics`; `token`: o de `metricsConfig.server`.
pub fn open(url: String, token: String, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| ShowPaidMonitoring::new(url, token, cx));
    // `sm:max-w-7xl`; `<div className="flex gap-4 py-4 w-full">`
    window.open_dialog(cx, move |dialog, _, _| {
        dialog.w(px(1280.)).child(div().flex().gap_4().py_4().w_full().child(view.clone()))
    });
}
