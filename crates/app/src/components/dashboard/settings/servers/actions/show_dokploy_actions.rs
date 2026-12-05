//! ≈ `servers/actions/show-dokploy-actions.tsx`: menú "Server" do servidor de Dokploy.

use dokploy_api::routers::settings;
use gpui_kit::*;

use super::Menu;
use crate::components::dashboard::settings::servers::gpu_support_modal;
use crate::components::dashboard::settings::web_server::toggle_panel_port::TogglePanelPort;
use crate::components::dashboard::settings::web_server::{show_modal_logs, update_server_ip};
use crate::components::ui::{dropdown_menu, sonner};
use crate::utils::api;

pub struct ShowDokployActions {
    menu: Menu,
    /// `reloadServer.isPending`
    reloading: bool,
    panel_port: Entity<TogglePanelPort>,
    _sub: Subscription,
}

impl ShowDokployActions {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let panel_port = cx.new(TogglePanelPort::new);
        let sub = cx.observe(&panel_port, |_, _, cx| cx.notify());
        Self {
            menu: Menu::default(),
            reloading: false,
            panel_port,
            _sub: sub,
        }
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.reloading = true;
        cx.notify();
        let request = api::call(cx, |c| async move { settings::reload_server(&c).await });
        cx.spawn(async move |this, cx| {
            // Dokploy mostra "Server Reloaded" tamén se falla (o servidor reiníciase).
            let _ = request.await;
            this.update(cx, |this, cx| {
                this.reloading = false;
                sonner::success("Server Reloaded", None, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn clean_queue(&mut self, cx: &mut Context<Self>) {
        let request = api::call(cx, |c| async move { settings::clean_all_deployment_queue(&c).await });
        cx.spawn(async move |_, cx| {
            let result = request.await;
            cx.update(|cx| match result {
                Ok(()) => sonner::success("Deployment queue cleaned", None, cx),
                Err(_) => sonner::error("Error cleaning deployment queue", cx),
            });
        })
        .detach();
    }
}

impl Render for ShowDokployActions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let item = |id: &'static str,
                    label: &'static str,
                    f: fn(&mut Self, &mut Window, &mut Context<Self>),
                    cx: &mut Context<Self>| {
            dropdown_menu::item(id)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.menu.close();
                    cx.notify();
                    f(this, window, cx);
                }))
                .child(label)
                .into_any_element()
        };
        let panel_port_label = self.panel_port.read(cx).label();
        let items = vec![
            item("server-reload", "Reload", |this, _, cx| this.reload(cx), cx),
            item(
                "server-terminal",
                "Terminal",
                |_, _, cx| {
                    // TODO(terminal): terminal_modal::open(None, window, cx)
                    sonner::error("Terminal pending", cx);
                },
                cx,
            ),
            item(
                "server-logs",
                "View Logs",
                |_, window, cx| show_modal_logs::open("dokploy", None, "swarm", window, cx),
                cx,
            ),
            item("server-gpu", "GPU Setup", |_, window, cx| gpu_support_modal::open(window, cx), cx),
            item("server-ip", "Update Server IP", |_, window, cx| update_server_ip::open(window, cx), cx),
            item(
                "server-panel-port",
                panel_port_label,
                |this, window, cx| this.panel_port.update(cx, |p, cx| p.open(window, cx)),
                cx,
            ),
            item("server-clean-queue", "Clean all deployment queue", |this, _, cx| this.clean_queue(cx), cx),
        ];
        self.menu
            .render("Server", self.reloading, px(224.), items, |this: &mut Self| &mut this.menu, cx)
    }
}
