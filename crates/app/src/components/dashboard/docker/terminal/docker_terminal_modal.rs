//! ≈ `components/dashboard/docker/terminal/docker-terminal-modal.tsx`: o diálogo "Docker
//! Terminal" dun contedor concreto (menú "Terminal" das táboas de contedores). Pechalo
//! pide confirmación, coma en Dokploy.

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use super::docker_terminal::DockerTerminal;
use crate::components::shared::dialog_action;
use crate::globals::color;

/// `sm:max-w-7xl`
pub const MODAL_WIDTH: f32 = 1280.;

/// Abre o terminal do contedor `container_id`.
pub fn open(
    container_id: String,
    server_id: Option<String>,
    service_id: Option<String>,
    window: &mut Window,
    cx: &mut App,
) {
    let terminal = cx.new(|cx| DockerTerminal::new(Some(container_id), server_id, service_id, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        terminal_dialog(dialog)
            .title(title("Docker Terminal", "Easy way to access to docker container"))
            .child(terminal.clone())
    });
}

/// `DialogTitle` + `DialogDescription`.
pub fn title(title: impl Into<SharedString>, description: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(title.into()))
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::NORMAL)
                .text_color(color::muted_foreground())
                .child(description),
        )
}

/// O diálogo dos terminais de contedor: ancho `max-w-7xl`, Escape vai ao terminal
/// (`onEscapeKeyDown={preventDefault}`) e pechar (X ou clic fóra) pide confirmación.
pub fn terminal_dialog(dialog: gpui_kit::component::dialog::Dialog) -> gpui_kit::component::dialog::Dialog {
    dialog
        .w(px(MODAL_WIDTH))
        .keyboard(false)
        .on_cancel(|_, window, cx| {
            confirm_close(window, cx);
            false
        })
}

/// "Are you sure you want to close the terminal?"
pub fn confirm_close(window: &mut Window, cx: &mut App) {
    dialog_action::confirm(
        window,
        cx,
        "Are you sure you want to close the terminal?",
        "By clicking the confirm button, the terminal will be closed.",
        // Este diálogo xa se está pechando: o seguinte aberto é o do terminal.
        |window, cx| window.defer(cx, |window, cx| window.close_dialog(cx)),
    );
}
