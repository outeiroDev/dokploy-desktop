//! ≈ `components/dashboard/settings/servers/handle-servers.tsx`: diálogo para crear
//! ("Run a command" / "Manual (SSH)") ou editar un servidor remoto.

use std::collections::HashMap;
use std::rc::Rc;

use dokploy_api::routers::{server, ssh_key, stripe};
use dokploy_api::schema::server::{Server, ServerInput};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputState, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::OnChange;
use super::connect_server::{self, ConnectServer, ConnectSession};
use super::setup_server::{self, SetupTab};
use super::ui::{self, fetch};
use crate::components::dashboard::application::form;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::select::{Select, SelectEvent};
use crate::components::ui::{sonner, tabs};
use crate::globals::color;
use crate::router::{self, Route, Settings};
use crate::utils::session;

/// Ancho útil do diálogo (`sm:max-w-3xl` menos o `p-6`).
const FORM_WIDTH: f32 = 720.;

/// Provedores recomendados (ligazóns de afiliado de Dokploy).
const PROVIDERS: [(&str, &str); 6] = [
    ("Hostinger - Get 20% Discount", "https://www.hostinger.com/vps-hosting?REFERRALCODE=1SIUMAURICI97"),
    ("American Cloud - Get $20 Credits", "https://app.americancloud.com/register?ref=dokploy"),
    ("DigitalOcean - Get $200 Credits", "https://m.do.co/c/db24efd43f35"),
    ("Hetzner - Get €20 Credits", "https://hetzner.cloud/?ref=vou4fhxJ1W2D"),
    ("Vultr", "https://www.vultr.com/?ref=9679828"),
    ("Linode", "https://www.linode.com/es/pricing/#compute-shared"),
];

/// Abre o diálogo. `server_id = None` crea (precisa a sesión de "Run a command").
pub fn open(
    server_id: Option<String>,
    connect: Option<Entity<ConnectSession>>,
    on_saved: OnChange,
    window: &mut Window,
    cx: &mut App,
) {
    let editing = server_id.is_some();
    let view = cx.new(|cx| HandleServers::new(server_id, connect, on_saved, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        let verb = if editing { "Edit" } else { "Create" };
        dialog
            .w(px(768.))
            .title(ui::dialog_header(
                format!("{verb} Server"),
                Some(if editing {
                    "Edit a server to deploy your applications remotely."
                } else {
                    "Create a server to deploy your applications remotely."
                }),
            ))
            .child(
                div()
                    .id("handle-server-scroll")
                    .max_h(window.viewport_size().height * 0.75)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Command,
    Manual,
}

pub struct HandleServers {
    server_id: Option<String>,
    server: Option<Server>,
    can_create_more_servers: Option<bool>,
    name: Entity<InputState>,
    description: Entity<TextareaState>,
    server_type: Entity<Select>,
    ssh_key: Entity<Select>,
    ip_address: Entity<InputState>,
    port: Entity<InputState>,
    username: Entity<InputState>,
    enable_docker_cleanup: bool,
    errors: HashMap<&'static str, &'static str>,
    error: Option<SharedString>,
    pending: bool,
    tab: Tab,
    connect: Option<Entity<ConnectServer>>,
    on_saved: OnChange,
    _subs: Vec<Subscription>,
}

impl HandleServers {
    fn new(
        server_id: Option<String>,
        connect: Option<Entity<ConnectSession>>,
        on_saved: OnChange,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = form::input_state("Hostinger Server", window, cx);
        let description = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("This server is for databases...")
                .rows(3)
        });
        let server_type = cx.new(|_| {
            Select::new("deploy", FORM_WIDTH)
                .placeholder("Select a server type")
                .options([("deploy", "Deploy Server"), ("build", "Build Server")])
        });
        let ssh_key = cx.new(|_| Select::new("", FORM_WIDTH).placeholder("Select a SSH Key"));
        let ip_address = form::input_state("192.168.1.100", window, cx);
        let port = form::input_state("22", window, cx);
        let username = form::input_state("root", window, cx);
        form::set_input(&port, "22", window, cx);
        form::set_input(&username, "root", window, cx);

        let subs = vec![cx.subscribe(&server_type, |_, _, _: &SelectEvent, cx| cx.notify())];

        // "Complete setup": cerra este diálogo e abre o setup na pestana Deployments.
        let connect = connect.map(|session| {
            let on_saved = on_saved.clone();
            let on_complete: connect_server::OnCompleteSetup = Rc::new(move |id, window, cx| {
                window.close_dialog(cx);
                setup_server::open(id, SetupTab::Deployments, Some(on_saved.clone()), window, cx);
            });
            cx.new(|cx| ConnectServer::new(session, on_complete, window, cx))
        });

        fetch(cx, |c| async move { stripe::can_create_more_servers(&c).await }, |this: &mut Self, r, _| {
            this.can_create_more_servers = r.ok()
        });
        fetch(cx, |c| async move { ssh_key::all(&c).await }, |this: &mut Self, r, cx| {
            let keys = r.unwrap_or_default();
            this.ssh_key.update(cx, |s, cx| {
                s.set_options(keys.into_iter().map(|k| (k.ssh_key_id, k.name)), cx)
            });
        });
        if let Some(id) = server_id.clone() {
            let request = crate::utils::api::call(cx, move |c| async move { server::one(&c, &id).await });
            cx.spawn_in(window, async move |this, cx| {
                if let Ok(s) = request.await {
                    this.update_in(cx, |this, window, cx| this.reset(s, window, cx)).ok();
                }
            })
            .detach();
        }

        Self {
            tab: Tab::Command,
            server_id,
            server: None,
            can_create_more_servers: None,
            name,
            description,
            server_type,
            ssh_key,
            ip_address,
            port,
            username,
            enable_docker_cleanup: true,
            errors: HashMap::new(),
            error: None,
            pending: false,
            connect,
            on_saved,
            _subs: subs,
        }
    }

    /// `form.reset({...data})`
    fn reset(&mut self, s: Server, window: &mut Window, cx: &mut Context<Self>) {
        form::set_input(&self.name, s.name.clone(), window, cx);
        let description = s.description.clone().unwrap_or_default();
        self.description.update(cx, |d, cx| d.set_value(description, window, cx));
        form::set_input(&self.ip_address, s.ip_address.clone(), window, cx);
        let port = if s.port == 0 { 22 } else { s.port };
        form::set_input(&self.port, port.to_string(), window, cx);
        let username = if s.username.is_empty() { "root".to_string() } else { s.username.clone() };
        form::set_input(&self.username, username, window, cx);
        let server_type = if s.server_type.is_empty() { "deploy".to_string() } else { s.server_type.clone() };
        self.server_type.update(cx, |sel, cx| sel.set_value(server_type, cx));
        let ssh_key_id = s.ssh_key_id.clone().unwrap_or_default();
        self.ssh_key.update(cx, |sel, cx| sel.set_value(ssh_key_id, cx));
        self.enable_docker_cleanup = s.enable_docker_cleanup;
        self.server = Some(s);
        cx.notify();
    }

    fn is_cloud_server(&self) -> bool {
        self.server.as_ref().is_some_and(|s| s.is_cloud_server)
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let name = self.name.read(cx).value().to_string();
        let ip_address = self.ip_address.read(cx).value().to_string();
        let ssh_key_id = self.ssh_key.read(cx).value().to_string();
        self.errors.clear();
        if name.is_empty() {
            self.errors.insert("name", "Name is required");
        }
        if ip_address.is_empty() {
            self.errors.insert("ipAddress", "IP Address is required");
        }
        if ssh_key_id.is_empty() {
            self.errors.insert("sshKeyId", "SSH Key is required");
        }
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }
        let port = self.port.read(cx).value().trim().parse::<u32>().unwrap_or(0);
        let username = self.username.read(cx).value().to_string();
        let input = ServerInput {
            server_id: self.server_id.clone(),
            name,
            description: self.description.read(cx).value().to_string(),
            ip_address: ip_address.trim().to_string(),
            port: if port == 0 { 22 } else { port },
            username: if username.is_empty() { "root".into() } else { username },
            ssh_key_id,
            server_type: self.server_type.read(cx).value().to_string(),
            enable_docker_cleanup: self.enable_docker_cleanup,
            command: None,
        };
        let editing = self.server_id.is_some();
        self.pending = true;
        self.error = None;
        let request = crate::utils::api::call(cx, move |c| async move {
            if editing { server::update(&c, &input).await } else { server::create(&c, &input).await }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        (this.on_saved)(window, cx);
                        sonner::success(if editing { "Server Updated" } else { "Server Created" }, None, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        this.error = Some(ui::message(&err));
                        sonner::error(
                            if editing { "Error updating a server" } else { "Error creating a server" },
                            cx,
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn field_error(&self, key: &str) -> Option<&'static str> {
        self.errors.get(key).copied()
    }

    fn manual_form(&self, cx: &mut Context<Self>) -> Div {
        let cloud = self.is_cloud_server();
        let is_deploy = self.server_type.read(cx).value().as_ref() == "deploy";
        let can_create = self.can_create_more_servers.unwrap_or(true);
        let is_owner = session::session(cx).read(cx).auth.as_ref().is_some_and(|a| a.role == "owner");
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when(!can_create, |el| {
                el.child(alert_block(AlertType::Warning, connect_server::upgrade_notice("manual-upgrade")).mt_4())
            })
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(
                form::item()
                    .child(form::label("Name"))
                    .child(form::text_input(&self.name))
                    .when_some(self.field_error("name"), |el, e| el.child(form::message(e))),
            )
            .child(
                form::item()
                    .child(form::label("Description"))
                    .child(Textarea::new(&self.description).min_h(px(80.))),
            )
            .child(
                form::item()
                    .child(form::label("Server Type"))
                    .child(self.server_type.clone())
                    .child(alert_block(AlertType::Info, connect_server::server_type_info(is_deploy)).mt_2()),
            )
            .when(cloud, |el| {
                el.child(alert_block(
                    AlertType::Info,
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1()
                        .child("This is a Cloud Server, so its IP, port, username and SSH key are managed by Dokploy Cloud.")
                        .when(is_owner, |el| {
                            el.child(
                                div()
                                    .id("manage-cloud-server")
                                    .underline()
                                    .cursor_pointer()
                                    .on_click(|_, window, cx| {
                                        window.close_dialog(cx);
                                        router::navigate(Route::Settings(Settings::CloudServers), window, cx);
                                    })
                                    .child("Manage it in Billing → Cloud Servers"),
                            )
                        }),
                ))
            })
            .child(
                form::item()
                    .child(form::label("Select a SSH Key"))
                    .child(
                        div()
                            .when(cloud, |el| el.opacity(0.5).occlude())
                            .child(self.ssh_key.clone()),
                    )
                    .when_some(self.field_error("sshKeyId"), |el, e| el.child(form::message(e))),
            )
            .child(
                div()
                    .grid()
                    .grid_cols(2)
                    .gap_4()
                    .child(
                        form::item()
                            .child(form::label("IP Address"))
                            .child(form::text_input(&self.ip_address).disabled(cloud))
                            .when_some(self.field_error("ipAddress"), |el, e| el.child(form::message(e))),
                    )
                    .child(
                        form::item()
                            .child(form::label("Port"))
                            .child(form::text_input(&self.port).disabled(cloud)),
                    ),
            )
            .child(
                form::item()
                    .child(form::label("Username"))
                    .child(form::text_input(&self.username).disabled(cloud))
                    .child(form::description(
                        "Use \"root\" or a non-root user with passwordless sudo access.",
                    )),
            )
            .child(form::switch_row(
                "server-docker-cleanup",
                "Enable Docker Cleanup",
                "Automatically prune unused Docker images daily. Keeps disk usage in check on this remote server.",
                self.enable_docker_cleanup,
                false,
                cx.listener(|this, _, _, cx| {
                    this.enable_docker_cleanup = !this.enable_docker_cleanup;
                    cx.notify();
                }),
            ))
            // `DialogFooter`
            .child(
                div().flex().justify_end().child(
                    Button::new("submit-server")
                        .loading(self.pending)
                        .disabled(!can_create && self.server_id.is_none())
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child(if self.server_id.is_some() { "Update" } else { "Create" }),
                ),
            )
    }
}

/// Lista de provedores recomendados e o aviso de debaixo.
fn providers() -> Div {
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(color::primary())
                .child("You may need to purchase or rent a Virtual Private Server (VPS) to proceed. We recommend using one of these heavily tested providers:"),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .mt_4()
                .pl_4()
                .text_sm()
                .text_color(color::muted_foreground())
                .children(PROVIDERS.iter().enumerate().map(|(i, (label, url))| {
                    let url = url.trim();
                    div().flex().gap_2().child("•").child(
                        div()
                            .id(("provider", i))
                            .underline()
                            .text_color(color::blue_400())
                            .cursor_pointer()
                            .on_click(move |_, _, cx| cx.open_url(url))
                            .child(*label),
                    )
                })),
        )
        .child(
            alert_block(
                AlertType::Info,
                "You are free to use whatever provider, but we recommend to use one of the above, to avoid issues.",
            )
            .mt_4()
            .px_4(),
        )
}

impl Render for HandleServers {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match (&self.server_id, &self.connect) {
            (None, Some(connect)) => {
                let tab = self.tab;
                div()
                    .flex()
                    .flex_col()
                    .child(
                        tabs::list()
                            .w_full()
                            .child(tabs::trigger(
                                "server-tab-command",
                                "Run a command",
                                tab == Tab::Command,
                                cx.listener(|this, _, _, cx| {
                                    this.tab = Tab::Command;
                                    cx.notify();
                                }),
                            ))
                            .child(tabs::trigger(
                                "server-tab-manual",
                                "Manual (SSH)",
                                tab == Tab::Manual,
                                cx.listener(|this, _, _, cx| {
                                    this.tab = Tab::Manual;
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(div().pt_2().child(match tab {
                        Tab::Command => div().child(connect.clone()),
                        Tab::Manual => self.manual_form(cx),
                    }))
            }
            _ => self.manual_form(cx),
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when(!self.is_cloud_server(), |el| el.child(providers()))
            .child(body)
    }
}
