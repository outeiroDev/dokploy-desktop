//! ≈ `components/dashboard/settings/web-server/terminal-modal.tsx`: diálogo "Terminal" cunha
//! shell SSH no servidor. Para o servidor de Dokploy (`local`) amosa tamén "Connection
//! settings"; ao gardalas reconecta (o `key` novo de Dokploy).

use dokploy_api::wss::terminal::LOCAL_SERVER_ID;
use gpui_kit::component::WindowExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Value, json};

use super::local_server_config::LocalServerConfig;
use super::terminal::Terminal;
use crate::components::dashboard::docker::terminal::docker_terminal_modal::MODAL_WIDTH;
use crate::globals::color;
use crate::utils::api;

/// `h-[552px]`
const HEIGHT: f32 = 552.;

/// Abre o terminal do servidor `server_id` (`None` = o servidor de Dokploy, `serverId="local"`).
///
/// É o `<TerminalModal serverId=…>` de Dokploy: úsano "Terminal" en Web Server
/// (`show-dokploy-actions.tsx`, local) e nos servidores remotos (`show-servers.tsx`).
#[allow(dead_code, reason = "a chaman Web Server e Remote Servers, que porta outro axente")]
pub fn open(server_id: Option<String>, window: &mut Window, cx: &mut App) {
    let server_id = server_id.filter(|s| !s.is_empty()).unwrap_or_else(|| LOCAL_SERVER_ID.to_string());
    let header = cx.new(|cx| Header::new(server_id.clone(), cx));
    let modal = cx.new(|cx| TerminalModal::new(server_id, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(MODAL_WIDTH))
            // `onEscapeKeyDown={preventDefault}`: Escape vai ao terminal.
            .keyboard(false)
            .title(header.clone())
            .child(modal.clone())
    });
}

/// `Terminal ({data?.name ?? serverId})` + "Easy way to access the server".
struct Header {
    server_id: String,
    name: Option<String>,
}

impl Header {
    fn new(server_id: String, cx: &mut Context<Self>) -> Self {
        if server_id != LOCAL_SERVER_ID {
            // `api.server.one` (só o nome).
            let id = server_id.clone();
            let request = api::call(cx, move |c| async move {
                c.query_with::<_, Value>("server.one", &json!({ "serverId": id })).await
            });
            cx.spawn(async move |this, cx| {
                if let Ok(server) = request.await {
                    this.update(cx, |this, cx| {
                        this.name = server["name"].as_str().map(str::to_string);
                        cx.notify();
                    })
                    .ok();
                }
            })
            .detach();
        }
        Self { server_id, name: None }
    }
}

impl Render for Header {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let name = self.name.clone().unwrap_or_else(|| self.server_id.clone());
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(format!("Terminal ({name})")))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::NORMAL)
                    .text_color(color::muted_foreground())
                    .child("Easy way to access the server"),
            )
    }
}

struct TerminalModal {
    server_id: String,
    config: Option<Entity<LocalServerConfig>>,
    terminal: Entity<Terminal>,
}

impl TerminalModal {
    fn new(server_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let config = (server_id == LOCAL_SERVER_ID).then(|| {
            let this = cx.entity().downgrade();
            cx.new(|cx| {
                LocalServerConfig::new(
                    move |cx| {
                        // `handleLocalServerConfigSave`: terminal novo = conexión nova.
                        this.update(cx, |this, cx| this.reconnect(cx)).ok();
                    },
                    window,
                    cx,
                )
            })
        });
        let terminal = cx.new(|cx| Terminal::new(server_id.clone(), cx));
        Self {
            server_id,
            config,
            terminal,
        }
    }

    fn reconnect(&mut self, cx: &mut Context<Self>) {
        let server_id = self.server_id.clone();
        self.terminal = cx.new(|cx| Terminal::new(server_id, cx));
        cx.notify();
    }
}

impl Render for TerminalModal {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.config.clone(), |el, config| el.child(config))
            .child(div().flex().flex_col().gap_4().h(px(HEIGHT)).child(self.terminal.clone()))
    }
}
