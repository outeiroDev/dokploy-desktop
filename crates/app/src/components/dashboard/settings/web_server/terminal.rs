//! ≈ `components/dashboard/settings/web-server/terminal.tsx`: shell SSH dun servidor polo
//! WebSocket `/terminal`. Para `local` manda o porto e o usuario de "Connection settings".

use std::rc::Rc;

use dokploy_api::wss::terminal::{self as wss_terminal, LOCAL_SERVER_ID, TerminalQuery};
use futures::FutureExt as _;
use gpui_kit::*;

use super::local_server_config::get_local_server_data;
use crate::components::dashboard::docker::terminal::terminal_view::{Connect, TerminalView};
use crate::globals::{color, radius};
use crate::utils::api;

pub struct Terminal {
    view: Entity<TerminalView>,
}

impl Terminal {
    pub fn new(server_id: String, cx: &mut Context<Self>) -> Self {
        let connect: Connect = Rc::new(move |cols, rows, input, output, cx| {
            let server_id = server_id.clone();
            // Lese ao conectar, coma `getLocalServerData()` no efecto.
            let local = (server_id == LOCAL_SERVER_ID).then(get_local_server_data);
            api::call(cx, move |c| async move {
                let query = TerminalQuery {
                    server_id: &server_id,
                    cols,
                    rows,
                    local: local.as_ref().map(|l| (l.port, l.username.as_str())),
                };
                wss_terminal::connect(&c, &query, input, output).await
            })
            .boxed_local()
        });
        Self {
            view: cx.new(|cx| TerminalView::new(connect, cx)),
        }
    }
}

impl Render for Terminal {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // `flex flex-col gap-4 h-full w-full` > `w-full h-full bg-transparent border rounded-lg p-2`
        div().flex().flex_col().size_full().child(
            div()
                .size_full()
                .rounded(radius::lg())
                .border_1()
                .border_color(color::border())
                .p_2()
                .child(self.view.clone()),
        )
    }
}
