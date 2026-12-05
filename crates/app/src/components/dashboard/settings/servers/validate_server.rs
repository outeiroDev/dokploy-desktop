//! ≈ `components/dashboard/settings/servers/validate-server.tsx`: pestana "Validate" do
//! setup (`server.validate`: que está instalado no servidor).

use dokploy_api::routers::server;
use dokploy_api::schema::server::{ServerValidation, ToolStatus};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::gpu_support::{section, status_row};
use super::ui::{self, fetch};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::card;
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::color;

pub struct ValidateServer {
    server_id: String,
    is_build: bool,
    data: Option<ServerValidation>,
    error: Option<SharedString>,
    /// `isPending`: a primeira carga.
    loading: bool,
    refreshing: bool,
}

impl ValidateServer {
    pub fn new(server_id: String, cx: &mut Context<Self>) -> Self {
        let id = server_id.clone();
        fetch(cx, move |c| async move { server::one(&c, &id).await }, |this: &mut Self, r, _| {
            this.is_build = r.is_ok_and(|s| s.is_build());
        });
        let mut this = Self {
            server_id,
            is_build: false,
            data: None,
            error: None,
            loading: true,
            refreshing: false,
        };
        this.load(cx);
        this
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let id = self.server_id.clone();
        fetch(cx, move |c| async move { server::validate(&c, &id).await }, |this: &mut Self, r, _| {
            this.loading = false;
            this.refreshing = false;
            match r {
                Ok(data) => {
                    this.data = Some(data);
                    this.error = None;
                }
                Err(err) => this.error = Some(ui::message(&err)),
            }
        });
    }
}

/// `description || (isEnabled ? "Installed" : "Not Installed")`
fn tool(label: &'static str, t: &ToolStatus) -> Div {
    let description = if t.enabled { format!("Installed: {}", t.version) } else { "Not Installed".into() };
    status_row(label, t.enabled, description)
}

fn flag(label: &'static str, ok: bool, yes: &str, no: &str) -> Div {
    status_row(label, ok, if ok { yes } else { no }.to_string())
}

impl Render for ValidateServer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = if self.loading {
            div()
                .flex()
                .items_center()
                .justify_center()
                .py_4()
                .text_color(color::muted_foreground())
                .child(div().mr_2().child(ui::spinner("validate-loading")))
                .child("Checking Server configuration")
        } else {
            let d = self.data.clone().unwrap_or_default();
            let build = self.is_build;
            let mut rows = vec![tool("Docker Installed", &d.docker)];
            if !build {
                rows.push(tool("RClone Installed", &d.rclone));
            }
            rows.push(tool("Nixpacks Installed", &d.nixpacks));
            rows.push(tool("Buildpacks Installed", &d.buildpacks));
            rows.push(tool("Railpack Installed", &d.railpack));
            if !build {
                rows.push(flag("Docker Swarm Initialized", d.is_swarm_installed, "Initialized", "Not Initialized"));
                rows.push(flag("Dokploy Network Created", d.is_dokploy_network_installed, "Created", "Not Created"));
                rows.push(tool("Traefik Installed", &d.traefik));
            }
            rows.push(flag("Main Directory Created", d.is_main_directory_installed, "Created", "Not Created"));
            let mode = d.privilege_mode.as_str();
            rows.push(status_row(
                "Privilege Mode",
                mode == "root" || mode == "sudo",
                match mode {
                    "root" => "Running as root",
                    "sudo" => "Running with sudo",
                    _ => "No sudo access (required for non-root)",
                }
                .to_string(),
            ));
            rows.push(flag(
                "Docker Group",
                d.docker_group_member,
                "User is in docker group",
                "User is not in docker group",
            ));
            div().child(section(
                "Status",
                if build {
                    "Shows the build server configuration status"
                } else {
                    "Shows the server configuration status"
                },
                rows,
            ))
        };

        card::card()
            .bg(color::background())
            .child(
                card::card_header()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .gap_2()
                            .w_full()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(icon(Lucide::PcCase).size_5())
                                            .child(div().text_xl().font_weight(FontWeight::MEDIUM).child("Setup Validation")),
                                    )
                                    .child(card::description("Check if your server is ready for deployment")),
                            )
                            .child(
                                Button::new("validate-refresh")
                                    .loading(self.refreshing)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.refreshing = true;
                                        this.load(cx);
                                        cx.notify();
                                    }))
                                    .when(!self.refreshing, |b| b.child(icon(Lucide::RefreshCw)))
                                    .child("Refresh"),
                            ),
                    )
                    .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e).w_full())),
            )
            .child(card::card_content().flex().flex_col().gap_4().child(body))
    }
}
