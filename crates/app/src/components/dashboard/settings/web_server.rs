//! ≈ `components/dashboard/settings/web-server.tsx`: tarxeta "Web Server" (menús Server,
//! Traefik e Space, actualizacións, IP, versión e limpeza diaria de Docker).
//!
//! Os submódulos son `components/dashboard/settings/web-server/*`. Os terminais
//! ([`docker_terminal_modal::open`], [`terminal_modal::open`]) úsanos tamén as páxinas de
//! servizos e de servidores.

pub mod docker_terminal_modal;
pub mod edit_traefik_env;
pub mod local_server_config;
pub mod manage_traefik_ports;
pub mod show_modal_logs;
pub mod terminal;
pub mod terminal_modal;
pub mod toggle_auto_check_updates;
pub mod toggle_panel_port;
pub mod update_server;
pub mod update_server_ip;
pub mod update_traefik_version;
pub mod update_webserver;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::servers::actions::show_dokploy_actions::ShowDokployActions;
use super::servers::actions::show_storage_actions::ShowStorageActions;
use super::servers::actions::show_traefik_actions::ShowTraefikActions;
use super::servers::actions::toggle_docker_cleanup::ToggleDockerCleanup;
use super::web_server_settings::{self, WebServerSettingsQuery};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::utils::session;

pub struct WebServer {
    settings: Entity<WebServerSettingsQuery>,
    dokploy: Entity<ShowDokployActions>,
    traefik: Entity<ShowTraefikActions>,
    storage: Entity<ShowStorageActions>,
    docker_cleanup: Entity<ToggleDockerCleanup>,
    _subs: Vec<Subscription>,
}

impl WebServer {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let settings = web_server_settings::get(cx);
        let session = session::session(cx);
        let subs = vec![
            cx.observe(&settings, |_, _, cx| cx.notify()),
            cx.observe(&session, |_, _, cx| cx.notify()),
        ];
        Self {
            settings,
            dokploy: cx.new(ShowDokployActions::new),
            traefik: cx.new(|cx| ShowTraefikActions::new(None, cx)),
            storage: cx.new(|_| ShowStorageActions::new(None)),
            docker_cleanup: cx.new(|cx| ToggleDockerCleanup::new(None, cx)),
            _subs: subs,
        }
    }
}

impl Render for WebServer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let server_ip = self.settings.read(cx).data.as_ref().and_then(|d| d.server_ip.clone());
        let version = session::session(cx).read(cx).version.clone().unwrap_or_default();

        let header = div()
            .flex()
            .flex_col()
            .gap_1p5()
            .p_6()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .items_center()
                    .text_xl()
                    .font_weight(FontWeight::MEDIUM)
                    .child(icon(Lucide::Server).size_6().text_color(color::muted_foreground()))
                    .child("Web Server"),
            )
            .child(card::description("Reload or clean the web server."));

        let ip = div()
            .flex()
            .items_center()
            .gap_1p5()
            .text_sm()
            .text_color(color::muted_foreground())
            .child(format!("Server IP: {}", server_ip.clone().unwrap_or_default()))
            .when_some(server_ip.filter(|ip| !ip.is_empty()), |el, ip| {
                el.child(
                    div()
                        .id("copy-server-ip")
                        .cursor_pointer()
                        .hover(|s| s.text_color(color::foreground()))
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(ip.clone()));
                            sonner::success("Copied to clipboard", None, cx);
                        })
                        .child(icon(Lucide::Copy).size_3p5()),
                )
            });

        // `grid md:grid-cols-2 gap-4`
        let cell = |el: AnyElement| div().flex_1().min_w_0().child(el);
        let grid = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .gap_4()
                    .child(cell(self.dokploy.clone().into_any_element()))
                    .child(cell(self.traefik.clone().into_any_element())),
            )
            .child(
                div()
                    .flex()
                    .gap_4()
                    .child(cell(self.storage.clone().into_any_element()))
                    .child(cell(update_server::trigger("check-for-updates").full_width().into_any_element())),
            );

        div().w_full().child(
            card::sidebar_card().p_2p5().rounded(radius::xl()).child(
                card::inner()
                    .child(header)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_6()
                            .px_6()
                            .py_6()
                            .border_t_1()
                            .border_color(color::border())
                            .child(grid)
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .justify_between()
                                    .gap_4()
                                    .child(ip)
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(color::muted_foreground())
                                            .child(format!("Version: {version}")),
                                    )
                                    .child(self.docker_cleanup.clone()),
                            ),
                    ),
            ),
        )
    }
}
