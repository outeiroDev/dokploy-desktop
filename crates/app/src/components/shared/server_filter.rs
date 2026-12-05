//! ≈ `components/shared/server-filter.tsx`: selector "Viewing server" (Dokploy Server
//! ou un servidor remoto). As páxinas que o usan reciben `ServerFilterEvent::Changed`.

use std::rc::Rc;

use dokploy_api::routers::server;
use dokploy_api::schema::docker::ServerSummary;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::docker::ui::card;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::dashboard::docker::ui::select::{SelectOption, select};
use crate::globals::color;
use crate::utils::api;
use crate::utils::session;

/// Valor do select para o servidor local.
const DOKPLOY_SERVER: &str = "dokploy-server";

pub enum ServerFilterEvent {
    Changed(Option<String>),
}

pub struct ServerFilter {
    servers: Option<Vec<ServerSummary>>,
    /// `?serverId=` pedido (pode non existir).
    requested: Option<String>,
    _load: Task<()>,
}

impl EventEmitter<ServerFilterEvent> for ServerFilter {}

impl ServerFilter {
    pub fn new(requested: Option<String>, cx: &mut Context<Self>) -> Self {
        let request = api::call(cx, |c| async move { server::with_ssh_key(&c).await });
        let load = cx.spawn(async move |this, cx| {
            let servers = request.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                this.servers = Some(servers);
                let id = this.server_id(cx);
                cx.emit(ServerFilterEvent::Changed(id));
                cx.notify();
            })
            .ok();
        });
        Self {
            servers: None,
            requested,
            _load: load,
        }
    }

    /// Servidor efectivo: o pedido se existe; en cloud, o primeiro remoto.
    pub fn server_id(&self, cx: &App) -> Option<String> {
        let servers = self.servers.as_deref().unwrap_or_default();
        if let Some(id) = &self.requested
            && servers.iter().any(|s| &s.server_id == id)
        {
            return Some(id.clone());
        }
        if session::session(cx).read(cx).is_cloud {
            return servers.first().map(|s| s.server_id.clone());
        }
        None
    }

    fn set(&mut self, value: &str, cx: &mut Context<Self>) {
        self.requested = (value != DOKPLOY_SERVER).then(|| value.to_string());
        let id = self.server_id(cx);
        cx.emit(ServerFilterEvent::Changed(id));
        cx.notify();
    }

    /// Estados de pantalla completa (cargando / cloud sen servidores); `None` = mostrar a páxina.
    pub fn blocking_state(&self, cx: &App) -> Option<AnyElement> {
        let Some(servers) = &self.servers else {
            return Some(
                card::outer()
                    .child(
                        card::inner()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .min_h(px(480.))
                            .child(
                                div()
                                    .text_lg()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(color::muted_foreground())
                                    .child("Loading..."),
                            )
                            .child(icon(Lucide::LoaderCircle).size_8().text_color(color::muted_foreground())),
                    )
                    .into_any_element(),
            );
        };
        let session = session::session(cx).read(cx);
        if session.is_cloud && servers.is_empty() {
            let can_create = session.permissions.can("server", "create");
            return Some(
                card::outer()
                    .child(
                        card::inner()
                            .items_center()
                            .justify_center()
                            .gap_5()
                            .min_h(px(480.))
                            .px_4()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size_16()
                                    .rounded_full()
                                    .bg(color::muted())
                                    .child(icon(Lucide::Server).size_8().text_color(color::muted_foreground())),
                            )
                            .child(div().text_lg().font_weight(FontWeight::MEDIUM).child("No servers yet"))
                            .child(div().text_sm().text_color(color::muted_foreground()).child(if can_create {
                                "This section works on your remote servers. Add your first server to start managing it from here."
                            } else {
                                "This section works on your remote servers. Ask an administrator to add a server to your organization."
                            })),
                    )
                    .into_any_element(),
            );
        }
        None
    }
}

impl Render for ServerFilter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let servers = self.servers.clone().unwrap_or_default();
        if servers.is_empty() {
            return div();
        }
        let is_cloud = session::session(cx).read(cx).is_cloud;
        let mut options = Vec::new();
        if !is_cloud {
            options.push(SelectOption::new(DOKPLOY_SERVER, "Dokploy Server (Local)"));
        }
        options.extend(
            servers
                .iter()
                .map(|s| SelectOption::new(s.server_id.clone(), format!("{}  {}", s.name, s.ip_address))),
        );
        let selected = self.server_id(cx).unwrap_or_else(|| DOKPLOY_SERVER.to_string());
        let this = cx.entity().downgrade();
        div()
            .flex()
            .w_full()
            .items_center()
            .justify_end()
            .gap_3()
            .child(
                div()
                    .text_sm()
                    .text_color(color::muted_foreground())
                    .whitespace_nowrap()
                    .child("Viewing server"),
            )
            .child(icon(Lucide::Server).text_color(color::muted_foreground()))
            .when(true, |el| {
                el.child(select("server-filter", px(260.), options, &selected, move |value, _, cx| {
                    this.update(cx, |this, cx| this.set(value, cx)).ok();
                }))
            })
    }
}

/// Contido que depende do servidor: recibe `None` para o servidor de Dokploy.
pub type Build = Rc<dyn Fn(Option<String>, &mut Window, &mut App) -> AnyView>;

impl ServerFilter {
    /// Hai servidores remotos (se non, o selector non se pinta).
    pub fn has_servers(&self) -> bool {
        self.servers.as_ref().is_some_and(|s| !s.is_empty())
    }

    /// Páxina co selector enriba e o contido de `build` debaixo, que se volve montar ao
    /// cambiar de servidor (o `key` de React). Para as páxinas sen `?serverId=` na ruta.
    pub fn view(build: Build, window: &mut Window, cx: &mut App) -> AnyView {
        cx.new(|cx| ServerScoped::new(build, window, cx)).into()
    }
}

struct ServerScoped {
    filter: Entity<ServerFilter>,
    build: Build,
    server_id: Option<String>,
    child: Option<AnyView>,
    _filter: Subscription,
}

impl ServerScoped {
    fn new(build: Build, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| ServerFilter::new(None, cx));
        let _filter = cx.subscribe_in(&filter, window, |this, _, ev: &ServerFilterEvent, window, cx| {
            let ServerFilterEvent::Changed(server_id) = ev;
            if this.child.is_none() || *server_id != this.server_id {
                this.server_id = server_id.clone();
                this.child = Some((this.build)(this.server_id.clone(), window, cx));
                cx.notify();
            }
        });
        Self {
            filter,
            build,
            server_id: None,
            child: None,
            _filter,
        }
    }
}

impl Render for ServerScoped {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let filter = self.filter.read(cx);
        if let Some(blocking) = filter.blocking_state(cx) {
            return div().w_full().child(blocking);
        }
        let has_servers = filter.has_servers();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .when(has_servers, |el| el.child(self.filter.clone()))
            .children(self.child.clone())
    }
}
