//! ≈ `components/dashboard/settings/servers/gpu-support-modal.tsx`: "GPU Setup" do servidor
//! de Dokploy (o menú "Server" da páxina Web Server).

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use super::gpu_support::GpuSupport;
use super::ui;

/// Abre o diálogo "Dokploy Server GPU Setup" (`serverId=""`: o servidor local).
pub fn open(window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| GpuSupport::new(None, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w(px(896.))
            .title(ui::dialog_header("Dokploy Server GPU Setup", None))
            .child(
                div()
                    .id("gpu-modal-scroll")
                    .max_h(window.viewport_size().height * 0.75)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}
