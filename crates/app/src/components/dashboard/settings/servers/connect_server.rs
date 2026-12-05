//! ≈ `components/dashboard/settings/servers/connect-server.tsx`: pestana "Run a command" de
//! `HandleServers`. Xera un comando `curl ... | sudo bash` que rexistra o servidor e
//! consulta `server.connectStatus` cada 3 s ata que conecta ou caduca.

use std::rc::Rc;
use std::time::Duration;

use dokploy_api::routers::server;
use dokploy_api::schema::server::ConnectedServer;
use gpui_kit::component::input::{InputState, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::ui::{self, fetch};
use crate::components::dashboard::application::form;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::select::{Select, SelectEvent};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::api;

/// O comando xerado e a chave que espera.
#[derive(Clone)]
pub struct PendingCommand {
    ssh_key_id: String,
    command: String,
    /// Segundos unix.
    expires_at: i64,
    run_setup: bool,
}

fn is_expired(pending: &PendingCommand) -> bool {
    chrono::Utc::now().timestamp() > pending.expires_at
}

/// `useConnectServer`: vive na páxina, non no diálogo, para que pechalo mentres corre o
/// comando siga consultando e garde o comando.
pub struct ConnectSession {
    pending: Option<PendingCommand>,
    connected: Option<ConnectedServer>,
    on_connected: Rc<dyn Fn(&mut App)>,
    _poll: Option<Task<()>>,
}

impl ConnectSession {
    pub fn new(on_connected: Rc<dyn Fn(&mut App)>) -> Self {
        Self {
            pending: None,
            connected: None,
            on_connected,
            _poll: None,
        }
    }

    fn set_pending(&mut self, pending: Option<PendingCommand>, cx: &mut Context<Self>) {
        self.connected = None;
        self._poll = None;
        if let Some(p) = &pending {
            let ssh_key_id = p.ssh_key_id.clone();
            let expires_at = p.expires_at;
            // `refetchInterval: data || isExpired ? false : 3000`
            self._poll = Some(cx.spawn(async move |this, cx| {
                loop {
                    let id = ssh_key_id.clone();
                    let Ok(request) = this.update(cx, |_, cx| {
                        api::call(cx, move |c| async move { server::connect_status(&c, &id).await })
                    }) else {
                        return;
                    };
                    if let Ok(Some(connected)) = request.await {
                        this.update(cx, |this, cx| {
                            this.connected = Some(connected);
                            sonner::success("Server connected", None, cx);
                            // `utils.server.all.invalidate()`, `sshKey.all`...
                            (this.on_connected.clone())(cx);
                            cx.notify();
                        })
                        .ok();
                        return;
                    }
                    if chrono::Utc::now().timestamp() > expires_at {
                        this.update(cx, |_, cx| cx.notify()).ok();
                        return;
                    }
                    cx.background_executor().timer(Duration::from_secs(3)).await;
                }
            }));
        }
        self.pending = pending;
        cx.notify();
    }
}

/// `onCompleteSetup(serverId)`
pub type OnCompleteSetup = Rc<dyn Fn(String, &mut Window, &mut App)>;

pub struct ConnectServer {
    session: Entity<ConnectSession>,
    name: Entity<InputState>,
    description: Entity<TextareaState>,
    server_type: Entity<Select>,
    enable_docker_cleanup: bool,
    run_setup: bool,
    can_create_more_servers: Option<bool>,
    name_error: Option<&'static str>,
    error: Option<SharedString>,
    pending: bool,
    on_complete_setup: OnCompleteSetup,
    _subs: Vec<Subscription>,
}

impl ConnectServer {
    pub fn new(
        session: Entity<ConnectSession>,
        on_complete_setup: OnCompleteSetup,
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
            Select::new("deploy", 720.)
                .placeholder("Select a server type")
                .options([("deploy", "Deploy Server"), ("build", "Build Server")])
        });
        let subs = vec![
            cx.observe(&session, |_, _, cx| cx.notify()),
            cx.subscribe(&server_type, |_, _, _: &SelectEvent, cx| cx.notify()),
        ];
        fetch(
            cx,
            |c| async move { dokploy_api::routers::stripe::can_create_more_servers(&c).await },
            |this: &mut Self, r, _| this.can_create_more_servers = r.ok(),
        );
        Self {
            session,
            name,
            description,
            server_type,
            enable_docker_cleanup: true,
            run_setup: false,
            can_create_more_servers: None,
            name_error: None,
            error: None,
            pending: false,
            on_complete_setup,
            _subs: subs,
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        // `z.string().trim().min(1).max(100)`
        let name = form::input_value(&self.name, cx);
        if name.is_empty() {
            self.name_error = Some("Name is required");
            cx.notify();
            return;
        }
        if name.chars().count() > 100 {
            self.name_error = Some("Name must be at most 100 characters");
            cx.notify();
            return;
        }
        self.name_error = None;
        self.error = None;
        self.pending = true;
        let description = self.description.read(cx).value().to_string();
        let description: String = description.chars().take(200).collect();
        let server_type = self.server_type.read(cx).value().to_string();
        let cleanup = self.enable_docker_cleanup;
        let run_setup = self.run_setup;
        let origin = api::base_url(cx).trim_end_matches('/').to_string();
        fetch(
            cx,
            move |c| async move {
                let description = (!description.is_empty()).then_some(description);
                server::generate_connect_command(&c, &name, description.as_deref(), &server_type, cleanup).await
            },
            move |this: &mut Self, result, cx| {
                this.pending = false;
                match result {
                    Ok(r) => {
                        let command = if run_setup {
                            format!("curl -fsSL \"{origin}/api/connect/{}?setup=true\" | sudo bash", r.token)
                        } else {
                            format!("curl -fsSL {origin}/api/connect/{} | sudo bash", r.token)
                        };
                        let pending = PendingCommand {
                            ssh_key_id: r.ssh_key_id,
                            command,
                            expires_at: r.expires_at,
                            run_setup,
                        };
                        this.session.update(cx, |s, cx| s.set_pending(Some(pending), cx));
                    }
                    Err(err) => this.error = Some(ui::message(&err)),
                }
            },
        );
        cx.notify();
    }

    fn render_connected(&self, pending: &PendingCommand, connected: &ConnectedServer) -> Div {
        let server_id = connected.server_id.clone();
        let session = self.session.clone();
        let session2 = self.session.clone();
        let on_complete = self.on_complete_setup.clone();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_3()
                    .p_4()
                    .rounded(radius::lg())
                    .border_1()
                    .border_color(color::border())
                    .child(icon(Lucide::CircleCheck).size_5().mt_0p5().text_color(color::green_500()))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .text_sm()
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(format!("{} is connected ({})", connected.name, connected.ip_address)),
                            )
                            .child(div().text_color(color::muted_foreground()).child(if pending.run_setup {
                                "Dokploy is installing Docker, Traefik and the rest of the server requirements. This takes a few minutes."
                            } else {
                                "Complete the setup to install Docker, Traefik and the rest of the server requirements. If the IP address is not right, fix it with Edit Server first."
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("connect-close")
                            .variant(Variant::Outline)
                            .on_click(move |_, window, cx| {
                                session.update(cx, |s, cx| s.set_pending(None, cx));
                                gpui_kit::component::WindowExt::close_dialog(window, cx);
                            })
                            .child("Close"),
                    )
                    .when(!pending.run_setup, |el| {
                        el.child(
                            Button::new("connect-complete-setup")
                                .on_click(move |_, window, cx| {
                                    session2.update(cx, |s, cx| s.set_pending(None, cx));
                                    on_complete(server_id.clone(), window, cx);
                                })
                                .child("Complete setup")
                                .child(icon(Lucide::Settings)),
                        )
                    }),
            )
    }

    fn render_pending(&self, pending: &PendingCommand) -> Div {
        let command = pending.command.clone();
        let session = self.session.clone();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .text_sm()
                    .child(format!(
                        "Run this command on your server as root. It adds Dokploy's SSH key and registers the server{}. It works once and expires in 1 hour.",
                        if pending.run_setup { ", then Dokploy installs its requirements" } else { "" }
                    ))
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .justify_between()
                            .gap_2()
                            .p_3()
                            .rounded(radius::lg())
                            .bg(color::muted())
                            .font_family("monospace")
                            .text_xs()
                            .child(div().flex_1().min_w_0().child(command.clone()))
                            .child(
                                div()
                                    .id("copy-connect-command")
                                    .flex_shrink_0()
                                    .cursor_pointer()
                                    .on_click(move |_, _, cx| ui::copy(command.clone(), "Copied to clipboard", cx))
                                    .child(icon(Lucide::Copy)),
                            ),
                    ),
            )
            .child(if is_expired(pending) {
                alert_block(AlertType::Warning, "This command expired. Start over to generate a new one.")
            } else {
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .p_4()
                    .rounded(radius::lg())
                    .border_1()
                    .border_color(color::border())
                    .text_sm()
                    .child(ui::spin("connect-waiting", icon(Lucide::LoaderCircle).text_color(color::muted_foreground())))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(div().font_weight(FontWeight::MEDIUM).child("Waiting for your server…"))
                            .child(
                                div()
                                    .text_color(color::muted_foreground())
                                    .child("This updates by itself when the command runs."),
                            ),
                    )
            })
            .child(
                div()
                    .id("connect-start-over")
                    .text_sm()
                    .text_color(color::muted_foreground())
                    .underline()
                    .cursor_pointer()
                    .on_click(move |_, _, cx| session.update(cx, |s, cx| s.set_pending(None, cx)))
                    .child("Start over"),
            )
    }
}

impl Render for ConnectServer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (pending, connected) = {
            let s = self.session.read(cx);
            (s.pending.clone(), s.connected.clone())
        };
        if let (Some(p), Some(c)) = (&pending, &connected) {
            return self.render_connected(p, c).into_any_element();
        }
        if let Some(p) = &pending {
            return self.render_pending(p).into_any_element();
        }

        let is_deploy = self.server_type.read(cx).value().as_ref() == "deploy";
        let can_create = self.can_create_more_servers.unwrap_or(true);
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when(self.can_create_more_servers == Some(false), |el| {
                el.child(alert_block(AlertType::Warning, upgrade_notice("connect-upgrade")))
            })
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(
                form::item()
                    .child(form::label("Name"))
                    .child(form::text_input(&self.name))
                    .when_some(self.name_error, |el, e| el.child(form::message(e))),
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
                    .child(alert_block(AlertType::Info, server_type_info(is_deploy)).mt_2()),
            )
            .child(form::switch_row(
                "connect-docker-cleanup",
                "Enable Docker Cleanup",
                "Automatically prune unused Docker images daily. Keeps disk usage in check on this remote server.",
                self.enable_docker_cleanup,
                false,
                cx.listener(|this, _, _, cx| {
                    this.enable_docker_cleanup = !this.enable_docker_cleanup;
                    cx.notify();
                }),
            ))
            .child(form::switch_row(
                "connect-run-setup",
                "Run the server setup",
                "Dokploy installs Docker, Traefik and the rest of the server requirements as soon as the server connects.",
                self.run_setup,
                false,
                cx.listener(|this, _, _, cx| {
                    this.run_setup = !this.run_setup;
                    cx.notify();
                }),
            ))
            .child(
                div().flex().justify_end().child(
                    Button::new("generate-connect-command")
                        .loading(self.pending)
                        .disabled(!can_create)
                        .on_click(cx.listener(|this, _, _, cx| this.submit(cx)))
                        .child("Generate command"),
                ),
            )
            .into_any_element()
    }
}

/// Texto do `AlertBlock` informativo de "Server Type".
pub fn server_type_info(deploy: bool) -> &'static str {
    if deploy {
        "Deploy servers are used to run your applications, databases, and services. They handle the deployment and execution of your projects."
    } else {
        "Build servers are dedicated to building your applications. They handle the compilation and build process, offloading this work from your deployment servers. Build servers won't appear in deployment options."
    }
}

/// "You cannot create more servers, Please upgrade your plan" (ligazón a Billing).
pub fn upgrade_notice(id: &'static str) -> Div {
    div()
        .flex()
        .flex_wrap()
        .gap_1()
        .child("You cannot create more servers,")
        .child(
            div()
                .id(id)
                .text_color(color::primary())
                .cursor_pointer()
                .on_click(|_, window, cx| {
                    gpui_kit::component::WindowExt::close_dialog(window, cx);
                    crate::router::navigate(
                        crate::router::Route::Settings(crate::router::Settings::Billing),
                        window,
                        cx,
                    );
                })
                .child("Please upgrade your plan"),
        )
}
