//! ≈ `components/shared/server-filter.tsx`: selector "Viewing server" enriba das
//! páxinas que traballan sobre un servidor (Schedules, Sandboxes, Traefik, Docker...).
//!
//! En Dokploy o servidor vai en `?serverId=`; aquí gárdase no propio compoñente e,
//! ao cambialo, vólvese montar o contido (igual que o `key` de React).

use std::rc::Rc;

use dokploy_api::routers::server;
use dokploy_api::schema::ServerOption;
use gpui_kit::component::IndexPath;
use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::Button;
use crate::components::compat_sst::card;
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};
use crate::router::{self, Route, Settings};
use crate::utils::{api, session};

const DOKPLOY_SERVER: &str = "dokploy-server";

/// Contido que depende do servidor: recibe `None` para o servidor de Dokploy.
pub type Build = Rc<dyn Fn(Option<String>, &mut Window, &mut App) -> AnyView>;

#[derive(Clone)]
pub struct ServerItem {
    value: String,
    name: SharedString,
    ip: Option<SharedString>,
}

impl SearchableListItem for ServerItem {
    type Value = String;

    fn title(&self) -> SharedString {
        self.name.clone()
    }

    fn render(&self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(self.name.clone())
            .map(|el| match &self.ip {
                Some(ip) => el.child(div().text_xs().text_color(color::muted_foreground()).child(ip.clone())),
                None => el.child(badge(BadgeVariant::Secondary, "Local").px_1p5().py_0()),
            })
    }

    fn value(&self) -> &String {
        &self.value
    }
}

pub struct ServerFilter {
    servers: Option<Vec<ServerOption>>,
    server_id: Option<String>,
    select: Option<Entity<SelectState<Vec<ServerItem>>>>,
    build: Build,
    child: Option<AnyView>,
    _subscriptions: Vec<Subscription>,
}

impl ServerFilter {
    pub fn view(build: Build, window: &mut Window, cx: &mut App) -> AnyView {
        cx.new(|cx| Self::new(build, window, cx)).into()
    }

    fn new(build: Build, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let request = api::call(cx, |c| async move { server::with_ssh_key_options(&c).await });
        cx.spawn_in(window, async move |this, cx| {
            let servers = request.await.unwrap_or_default();
            this.update_in(cx, |this, window, cx| this.loaded(servers, window, cx)).ok();
        })
        .detach();
        Self {
            servers: None,
            server_id: None,
            select: None,
            build,
            child: None,
            _subscriptions: Vec::new(),
        }
    }

    fn loaded(&mut self, servers: Vec<ServerOption>, window: &mut Window, cx: &mut Context<Self>) {
        let is_cloud = session::session(cx).read(cx).is_cloud;
        // Cloud non ten servidor local: colle o primeiro remoto.
        self.server_id = if is_cloud { servers.first().map(|s| s.server_id.clone()) } else { None };

        if !servers.is_empty() {
            let mut items = Vec::new();
            if !is_cloud {
                items.push(ServerItem {
                    value: DOKPLOY_SERVER.into(),
                    name: "Dokploy Server".into(),
                    ip: None,
                });
            }
            items.extend(servers.iter().map(|s| ServerItem {
                value: s.server_id.clone(),
                name: s.name.clone().into(),
                ip: Some(s.ip_address.clone().into()),
            }));
            let current = self.server_id.clone().unwrap_or_else(|| DOKPLOY_SERVER.into());
            let ix = items.iter().position(|i| i.value == current).unwrap_or(0);
            let select = cx.new(|cx| SelectState::new(items, Some(IndexPath::default().row(ix)), window, cx));
            self._subscriptions.push(cx.subscribe_in(
                &select,
                window,
                |this, _, event: &SelectEvent<Vec<ServerItem>>, window, cx| {
                    let SelectEvent::Confirm(Some(value)) = event else { return };
                    let next = (value != DOKPLOY_SERVER).then(|| value.clone());
                    if next != this.server_id {
                        this.server_id = next;
                        this.child = Some((this.build)(this.server_id.clone(), window, cx));
                        cx.notify();
                    }
                },
            ));
            self.select = Some(select);
        }
        if !(is_cloud && servers.is_empty()) {
            self.child = Some((self.build)(self.server_id.clone(), window, cx));
        }
        self.servers = Some(servers);
        cx.notify();
    }
}

impl Render for ServerFilter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(servers) = &self.servers else {
            return card::page(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .items_center()
                    .justify_center()
                    .min_h(px(540.))
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(color::muted_foreground())
                            .child("Loading..."),
                    )
                    .child(icon(Lucide::LoaderCircle).size_8().text_color(color::muted_foreground())),
            )
            .into_any_element();
        };

        let session = session::session(cx).read(cx);
        if session.is_cloud && servers.is_empty() {
            let can_create = session.permissions.can("server", "create");
            return card::page(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_5()
                    .min_h(px(540.))
                    .px_4()
                    .rounded(radius::xl())
                    .border_1()
                    .border_dashed()
                    .border_color(color::border())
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
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_1p5()
                            .max_w(px(448.))
                            .text_center()
                            .child(div().text_lg().font_weight(FontWeight::MEDIUM).child("No servers yet"))
                            .child(div().text_sm().text_color(color::muted_foreground()).child(if can_create {
                                "This section works on your remote servers. Add your first server to start managing it from here."
                            } else {
                                "This section works on your remote servers. Ask an administrator to add a server to your organization."
                            })),
                    )
                    .when(can_create, |el| {
                        el.child(
                            Button::new("add-server")
                                .on_click(|_, window, cx| {
                                    router::navigate(Route::Settings(Settings::Servers), window, cx)
                                })
                                .child(icon(Lucide::Plus))
                                .child("Add Server"),
                        )
                    }),
            )
            .into_any_element();
        }

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .when_some(self.select.clone(), |el, select| {
                el.child(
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
                        .child(Select::new(&select).w(px(260.))),
                )
            })
            .children(self.child.clone())
            .into_any_element()
    }
}
