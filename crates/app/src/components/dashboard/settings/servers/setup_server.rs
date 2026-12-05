//! ≈ `components/dashboard/settings/servers/setup-server.tsx`: diálogo "Setup Server" coas
//! pestanas SSH Keys, Deployments (o script de setup con logs en vivo), Validate,
//! Monitoring (só cloud) e GPU Setup.
//!
//! Os logs chegan pola subscription `server.setupWithLogs` (WebSocket `/drawer-logs`) e
//! píntanse no `DrawerLogs` compartido.

use dokploy_api::routers::server;
use dokploy_api::schema::server::Server;
use gpui_kit::component::WindowExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::OnChange;
use super::edit_script;
use super::gpu_support::GpuSupport;
use super::setup_monitoring::SetupMonitoring;
use super::ui::{self, fetch};
use super::validate_server::ValidateServer;
use crate::components::dashboard::shared::drawer_logs::{self, DrawerLogs};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Size};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, tabs};
use crate::globals::{color, radius};
use crate::utils::session;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SetupTab {
    SshKeys,
    Deployments,
    Validate,
    Monitoring,
    GpuSetup,
}

/// Abre o diálogo. `on_close`: o `onOpenChange(false)` de Dokploy (recarga a lista).
pub fn open(server_id: String, default_tab: SetupTab, on_close: Option<OnChange>, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| SetupServer::new(server_id, default_tab, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        let on_close = on_close.clone();
        dialog
            .w(px(896.))
            .title(ui::dialog_header(
                div().flex().items_center().gap_2().child(icon(Lucide::Server).size_5()).child("Setup Server"),
                Some("To setup a server, please click on the button below."),
            ))
            .on_close(move |_, window, cx| {
                if let Some(f) = &on_close {
                    f(window, cx);
                }
            })
            .child(
                div()
                    .id("setup-server-scroll")
                    .max_h(window.viewport_size().height * 0.75)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}

pub struct SetupServer {
    server_id: String,
    server: Option<Server>,
    tab: SetupTab,
    validate: Option<Entity<ValidateServer>>,
    monitoring: Option<Entity<SetupMonitoring>>,
    gpu: Option<Entity<GpuSupport>>,
    drawer: Entity<DrawerLogs>,
    /// `isDeploying`: a subscription `setupWithLogs` aberta.
    deploying: Option<Task<()>>,
    _session: Subscription,
}

impl SetupServer {
    fn new(server_id: String, tab: SetupTab, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let id = server_id.clone();
        fetch(cx, move |c| async move { server::one(&c, &id).await }, |this: &mut Self, r, _| {
            this.server = r.ok();
        });
        let mut this = Self {
            server_id,
            server: None,
            tab,
            validate: None,
            monitoring: None,
            gpu: None,
            drawer: DrawerLogs::new(cx),
            deploying: None,
            _session: cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
        };
        this.select(tab, window, cx);
        this
    }

    /// As pestanas de Radix montan o contido ao activalas: aquí créanse a primeira vez.
    fn select(&mut self, tab: SetupTab, window: &mut Window, cx: &mut Context<Self>) {
        self.tab = tab;
        let id = self.server_id.clone();
        match tab {
            SetupTab::Validate if self.validate.is_none() => {
                self.validate = Some(cx.new(|cx| ValidateServer::new(id, cx)));
            }
            SetupTab::Monitoring if self.monitoring.is_none() => {
                self.monitoring = Some(cx.new(|cx| SetupMonitoring::new(Some(id), window, cx)));
            }
            SetupTab::GpuSetup if self.gpu.is_none() => {
                self.gpu = Some(cx.new(|cx| GpuSupport::new(Some(id), cx)));
            }
            _ => {}
        }
        cx.notify();
    }

    /// `setIsDeploying(true)`: abre o panel e escoita `server.setupWithLogs`.
    fn setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.server_id.clone();
        self.drawer.update(cx, |d, cx| d.clear(cx));
        let drawer = self.drawer.clone();
        self.deploying = Some(drawer_logs::subscribe(
            cx,
            move |c, tx| async move { server::setup_with_logs(&c, &id, tx).await },
            move |this: &mut Self, line, cx| {
                drawer.update(cx, |d, cx| d.push(&line, cx));
                if line == "Deployment completed successfully!" {
                    this.deploying = None;
                }
                cx.notify();
            },
            |this, result, cx| {
                if let Err(err) = result {
                    eprintln!("Deployment logs error: {err:#}");
                }
                this.deploying = None;
                cx.notify();
            },
        ));
        let this = cx.entity().downgrade();
        drawer_logs::open(
            self.drawer.clone(),
            move |_, cx| {
                // `onClose`: vacía os logs e corta a subscription.
                this.update(cx, |this, cx| {
                    this.drawer.update(cx, |d, cx| d.clear(cx));
                    this.deploying = None;
                    cx.notify();
                })
                .ok();
            },
            window,
            cx,
        );
        cx.notify();
    }

    fn ssh_keys_tab(&self, server: &Server) -> Div {
        let key = server.ssh_key.clone().unwrap_or_default();
        let public_key = key.public_key.clone();
        let login = format!("ssh {}@{}", server.username, server.ip_address);
        let authorize = format!("echo \"{}\" >> ~/.ssh/authorized_keys", key.public_key);
        let copy_icon = |id: &'static str, text: String, message: &'static str| {
            div()
                .id(id)
                .cursor_pointer()
                .on_click(move |_, _, cx| ui::copy(text.clone(), message, cx))
                .child(icon(Lucide::Copy))
        };
        let numbered = |items: &[&str]| div().flex().flex_col().children(items.iter().map(|i| div().child(i.to_string())));
        div()
            .flex()
            .flex_col()
            .gap_2()
            .pt_3()
            .text_sm()
            .text_color(color::muted_foreground())
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color::primary())
                    .child("You have two options to add SSH Keys to your server:"),
            )
            .child(numbered(&[
                "1. Add the public SSH Key when you create a server in your preferred provider (Hostinger, Digital Ocean, Hetzner, etc) ",
                "2. Add The SSH Key to Server Manually",
            ]))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_color(color::primary())
                    .child(format!("Copy Public Key ({})", key.name))
                    .child(
                        div()
                            .id("copy-public-key")
                            .cursor_pointer()
                            .text_color(color::muted_foreground())
                            .on_click(move |_, _, cx| {
                                let text =
                                    if public_key.is_empty() { "Generate a SSH Key".to_string() } else { public_key.clone() };
                                ui::copy(text, "SSH Copied to clipboard", cx)
                            })
                            .child(icon(Lucide::Copy)),
                    ),
            )
            .child(
                ui::bordered()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .mt_2()
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color::primary())
                            .child("Automatic process"),
                    )
                    .child(
                        div()
                            .id("view-tutorial")
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_color(color::primary())
                            .cursor_pointer()
                            .on_click(|_, _, cx| {
                                cx.open_url("https://docs.dokploy.com/docs/core/remote-servers/instructions#requirements")
                            })
                            .child("View Tutorial")
                            .child(icon(Lucide::ExternalLink)),
                    ),
            )
            .child(
                ui::bordered()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color::primary())
                            .child("Manual process"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child("1. Login to your server ")
                            .child(
                                div()
                                    .p_1()
                                    .rounded(radius::lg())
                                    .bg(color::secondary())
                                    .text_color(color::primary())
                                    .child(login.clone()),
                            )
                            .child(copy_icon("copy-ssh-login", login, "Copied to clipboard")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child("2. When you are logged in run the following command")
                            .child(
                                div()
                                    .relative()
                                    .w_full()
                                    .mt_2()
                                    .p_3()
                                    .pr_8()
                                    .rounded(radius::md())
                                    .border_1()
                                    .border_color(color::border())
                                    .font_family("monospace")
                                    .text_xs()
                                    .opacity(0.6)
                                    .text_color(color::foreground())
                                    .child(authorize.clone())
                                    .child(div().absolute().right_2().top_2().child(copy_icon(
                                        "copy-authorize-key",
                                        authorize,
                                        "Copied to clipboard",
                                    ))),
                            ),
                    )
                    .child(div().mt_1().child(
                        "3. You're done, you can test the connection by entering to the terminal or by setting up the server tab.",
                    )),
            )
            .child(
                ui::bordered()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color::primary())
                            .child("Supported Distros:"),
                    )
                    .child("We strongly recommend to use the following distros to ensure the best experience:")
                    .child(numbered(&[
                        "1. Ubuntu 24.04 LTS",
                        "2. Ubuntu 23.10 LTS ",
                        "3. Ubuntu 22.04 LTS",
                        "4. Ubuntu 20.04 LTS",
                        "5. Ubuntu 18.04 LTS",
                        "6. Debian 12",
                        "7. Debian 11",
                        "8. Debian 10",
                        "9. Fedora 40",
                        "10. Centos 9",
                        "11. Centos 8",
                    ])),
            )
    }

    fn deployments_tab(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let server_id = self.server_id.clone();
        let this = cx.entity().downgrade();
        let min_h = window.viewport_size().height * 0.25;
        card::card()
            .bg(color::background())
            .child(
                card::card_header()
                    .child(div().text_xl().font_weight(FontWeight::MEDIUM).child("Setup Server"))
                    .child(card::description("To setup a server, please click on the button below.")),
            )
            .child(
                card::card_content().flex().flex_col().gap_4().items_center().min_h(min_h).child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .items_center()
                        .justify_center()
                        .max_w(px(576.))
                        .min_h(min_h)
                        .child(
                            div()
                                .text_sm()
                                .text_color(color::muted_foreground())
                                .text_center()
                                .child("When your server is ready, you can click on the button below, to directly run the script we use for setup the server or directly modify the script"),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(edit_script::trigger(server_id))
                                .child(Button::new("run-setup-server").on_click(move |_, window, cx| {
                                    let this = this.clone();
                                    dialog_action::confirm(
                                        window,
                                        cx,
                                        "Setup Server?",
                                        "This will setup the server and all associated data",
                                        move |window, cx| {
                                            this.update(cx, |this, cx| this.setup(window, cx)).ok();
                                        },
                                    );
                                })
                                .child("Setup Server")),
                        ),
                ),
            )
    }
}

impl Render for SetupServer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(server) = self.server.clone() else {
            return div()
                .flex()
                .justify_center()
                .py_6()
                .child(ui::spin("setup-server-loading", icon(Lucide::LoaderCircle).size_5().text_color(color::muted_foreground())))
                .into_any_element();
        };
        if server.ssh_key_id.is_none() {
            return div()
                .flex()
                .flex_col()
                .gap_2()
                .pt_3()
                .child(alert_block(
                    AlertType::Warning,
                    "Please add a SSH Key to your server before setting up the server. you can assign a SSH Key to your server in Edit Server.",
                ))
                .into_any_element();
        }
        let is_build = server.is_build();
        let is_cloud = session::session(cx).read(cx).is_cloud;
        let mut triggers = vec![
            (SetupTab::SshKeys, "SSH Keys"),
            (SetupTab::Deployments, "Deployments"),
            (SetupTab::Validate, "Validate"),
        ];
        if !is_build {
            if is_cloud {
                triggers.push((SetupTab::Monitoring, "Monitoring"));
            }
            triggers.push((SetupTab::GpuSetup, "GPU Setup"));
        }
        let list = tabs::list().w(px(700.)).children(triggers.into_iter().map(|(tab, label)| {
            tabs::trigger(
                SharedString::from(format!("setup-tab-{label}")),
                label,
                self.tab == tab,
                cx.listener(move |this, _, window, cx| this.select(tab, window, cx)),
            )
        }));

        let content: AnyElement = match self.tab {
            SetupTab::SshKeys => self.ssh_keys_tab(&server).into_any_element(),
            SetupTab::Deployments => self.deployments_tab(window, cx).into_any_element(),
            SetupTab::Validate => div()
                .pt_3()
                .when_some(self.validate.clone(), |el, v| el.child(v))
                .into_any_element(),
            SetupTab::Monitoring => div()
                .pt_3()
                .when_some(self.monitoring.clone(), |el, v| {
                    el.child(
                        div()
                            .rounded(radius::xl())
                            .bg(color::background())
                            .shadow_md()
                            .border_1()
                            .border_color(color::border())
                            .child(v),
                    )
                })
                .into_any_element(),
            SetupTab::GpuSetup => div()
                .pt_3()
                .when_some(self.gpu.clone(), |el, v| el.child(v))
                .into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .child(alert_block(
                AlertType::Info,
                "You can connect as root or as a non-root user with passwordless sudo access. If using a non-root user, ensure passwordless sudo is configured.",
            ))
            .child(div().flex().flex_col().gap_2().min_w_0().child(list).child(content))
            .into_any_element()
    }
}

/// `<Button className="w-full" size="sm">Setup Server <Settings /></Button>` (o disparador por defecto).
pub fn default_trigger(id: impl Into<ElementId>, server_id: String, on_close: OnChange) -> Button {
    Button::new(id)
        .size(Size::Sm)
        .full_width()
        .on_click(move |_, window, cx| open(server_id.clone(), SetupTab::SshKeys, Some(on_close.clone()), window, cx))
        .child("Setup Server ")
        .child(icon(Lucide::Settings))
}
