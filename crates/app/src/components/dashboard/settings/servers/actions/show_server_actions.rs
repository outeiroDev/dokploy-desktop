//! ≈ `servers/actions/show-server-actions.tsx`: diálogo "Web server settings" dun servidor
//! remoto cos menús Traefik e Space e o interruptor de limpeza diaria de Docker.

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use super::show_storage_actions::ShowStorageActions;
use super::show_traefik_actions::ShowTraefikActions;
use super::toggle_docker_cleanup::ToggleDockerCleanup;
use crate::globals::color;

pub fn open(server_id: String, window: &mut Window, cx: &mut App) {
    let id = Some(server_id);
    let traefik = cx.new(|cx| ShowTraefikActions::new(id.clone(), cx));
    let storage = cx.new(|_| ShowStorageActions::new(id.clone()));
    let cleanup = cx.new(|cx| ToggleDockerCleanup::new(id, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(576.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child("Web server settings"))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child("Reload or clean the web server."),
                    ),
            )
            .child(
                div()
                    .grid()
                    .grid_cols(2)
                    .w_full()
                    .gap_4()
                    .child(traefik.clone())
                    .child(storage.clone())
                    .child(cleanup.clone()),
            )
    });
}
