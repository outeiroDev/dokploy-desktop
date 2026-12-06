//! ≈ `advanced/show-build-server.tsx`: servidor e rexistro de build (van xuntos ou ningún).

use dokploy_api::routers::{registry, server};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Map, Value};

use super::{ServiceData, reload, update_service};
use crate::components::dashboard::shared::form_select::{FormSelect, FormSelectEvent, SelectOption};
use crate::components::dashboard::shared::layout;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, form};
use crate::globals::color;
use crate::router::{self, Route, Settings};
use crate::utils::api::{self, OnError};

pub struct ShowBuildServer {
    service: Entity<ServiceData>,
    build_server: Entity<FormSelect>,
    build_registry: Entity<FormSelect>,
    /// `api.registry.all` (`None` mentres carga).
    registries: Option<usize>,
    error: Option<SharedString>,
    pending: bool,
    _subscriptions: Vec<Subscription>,
}

impl ShowBuildServer {
    pub fn new(service: Entity<ServiceData>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let none = || vec![SelectOption::new("none", "None")];
        let build_server = FormSelect::build("Select a build server", none(), cx);
        let build_registry = FormSelect::build("Select a registry", none(), cx);
        let subscriptions = vec![
            cx.observe_in(&service, window, |this, _, _, cx| this.reset(cx)),
            // "If setting to "none", also reset build registry to "none"" (e viceversa).
            cx.subscribe(&build_server, |this, select, _: &FormSelectEvent, cx| {
                if select.read(cx).selected() == Some("none") {
                    this.build_registry.update(cx, |s, cx| s.set_value("none", cx));
                }
            }),
            cx.subscribe(&build_registry, |this, select, _: &FormSelectEvent, cx| {
                if select.read(cx).selected() == Some("none") {
                    this.build_server.update(cx, |s, cx| s.set_value("none", cx));
                }
            }),
        ];

        let servers = api::call(cx, |c| async move { server::build_servers(&c).await });
        let registries = api::call(cx, |c| async move { registry::all(&c).await });
        cx.spawn(async move |this, cx| {
            let (servers, registries) = (servers.await.unwrap_or_default(), registries.await.unwrap_or_default());
            this.update(cx, |this, cx| {
                let mut options = none();
                options.extend(
                    servers
                        .iter()
                        .map(|s| SelectOption::new(s.server_id.clone(), s.name.clone()).hint(s.ip_address.clone())),
                );
                let label = format!("Build Servers ({})", servers.len());
                this.build_server.update(cx, |s, cx| {
                    s.set_options(options, cx);
                    s.set_footer(Some(label.into()), cx);
                });
                let mut options = none();
                options.extend(registries.iter().map(|r| {
                    let s = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
                    SelectOption::new(s("registryId"), s("registryName"))
                }));
                let label = format!("Registries ({})", registries.len());
                this.build_registry.update(cx, |s, cx| {
                    s.set_options(options, cx);
                    s.set_footer(Some(label.into()), cx);
                });
                this.registries = Some(registries.len());
                cx.notify();
            })
            .ok();
        })
        .detach();

        let mut this = Self {
            service,
            build_server,
            build_registry,
            registries: None,
            error: None,
            pending: false,
            _subscriptions: subscriptions,
        };
        this.reset(cx);
        this
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        let service = self.service.read(cx);
        if service.data.is_none() {
            return;
        }
        let get = |k: &str| service.field(k).and_then(Value::as_str).unwrap_or("none").to_string();
        let (server, registry) = (get("buildServerId"), get("buildRegistryId"));
        self.build_server.update(cx, |s, cx| s.set_value(server.clone(), cx));
        self.build_registry.update(cx, |s, cx| s.set_value(registry.clone(), cx));
        cx.notify();
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pick = |s: &Entity<FormSelect>, cx: &App| {
            s.read(cx).selected().filter(|v| !v.is_empty() && *v != "none").map(str::to_string)
        };
        let (server, registry) = (pick(&self.build_server, cx), pick(&self.build_registry, cx));
        if server.is_some() != registry.is_some() {
            self.error = Some(
                "Both Build Server and Build Registry must be selected together, or both set to None".into(),
            );
            cx.notify();
            return;
        }
        self.error = None;
        let mut fields = Map::new();
        fields.insert("buildServerId".into(), server.map(Value::String).unwrap_or(Value::Null));
        fields.insert("buildRegistryId".into(), registry.map(Value::String).unwrap_or(Value::Null));
        self.pending = true;
        cx.notify();
        let request = update_service(&self.service, fields, cx);
        api::mutate(
            request,
            "Build Server Settings Updated",
            OnError::Toast("Error updating build server settings"),
            window,
            cx,
            |this, ok, _, cx| {
                this.pending = false;
                if ok {
                    reload(&this.service, cx);
                }
            },
        );
    }
}

impl Render for ShowBuildServer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let no_registries = self.registries.is_none_or(|n| n == 0);
        layout::card()
            .child(
                card::card_header().child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(icon(Lucide::Server).size_6().text_color(color::muted_foreground()))
                        .child(layout::header_text(
                            "Build Server",
                            "Configure a dedicated server for building your application.",
                        )),
                ),
            )
            .child(
                card::card_content()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(alert_block(
                        AlertType::Info,
                        "Build servers offload the build process from your deployment servers. Select a build server and registry to use for building your application.",
                    ))
                    .child(alert_block(
                        AlertType::Info,
                        layout::rich(&[
                            ("📊 ", false),
                            ("Important:", true),
                            (
                                " Once the build finishes, you'll need to wait a few seconds for the deployment server to download the image. These download logs will ",
                                false,
                            ),
                            ("NOT", true),
                            (" appear in the build deployment logs. Check the ", false),
                            ("Logs", true),
                            (" tab to see when the container starts running.", false),
                        ]),
                    ))
                    .child(alert_block(
                        AlertType::Info,
                        layout::rich(&[
                            ("Note:", true),
                            (
                                " Build Server and Build Registry must be configured together. You can either select both or set both to None.",
                                false,
                            ),
                        ]),
                    ))
                    .when(no_registries, |el| {
                        el.child(alert_block(
                            AlertType::Warning,
                            div()
                                .flex()
                                .flex_wrap()
                                .child("You need to add at least one registry to use build servers. Please go to\u{a0}")
                                .child(
                                    div()
                                        .id("build-server-registry-link")
                                        .text_color(color::primary())
                                        .underline()
                                        .cursor_pointer()
                                        .on_click(|_, window, cx| {
                                            router::navigate(Route::Settings(Settings::Registry), window, cx)
                                        })
                                        .child("Settings"),
                                )
                                .child("\u{a0}to add a registry."),
                        ))
                    })
                    .child(form::field(
                        form::label("Build Server"),
                        self.build_server.clone(),
                        Some("Select a build server to handle the build process for this application."),
                        self.error.clone(),
                    ))
                    .child(form::field(
                        form::label("Build Registry"),
                        self.build_registry.clone(),
                        Some("Select a registry to store the built images from the build server."),
                        None,
                    ))
                    .child(
                        div().flex().w_full().justify_end().child(
                            Button::new("save-build-server")
                                .loading(self.pending)
                                .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                                .child("Save"),
                        ),
                    ),
            )
    }
}
