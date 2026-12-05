//! ≈ `settings/servers/gpu-support-modal.tsx`: diálogo "Dokploy Server GPU Setup"
//! (elemento "GPU Setup" do menú "Server").

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use super::gpu_support::GpuSupport;

pub fn open(window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| GpuSupport::new(String::new(), cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w(px(896.))
            .title(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Dokploy Server GPU Setup"))
            .child(
                div()
                    .id("gpu-support-scroll")
                    .max_h(window.viewport_size().height * 0.8)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}
