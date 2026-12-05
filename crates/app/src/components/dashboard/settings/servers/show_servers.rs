//! ≈ `components/dashboard/settings/servers/show-servers.tsx`: a páxina "Servers" (tarxetas
//! cos servidores remotos e as súas accións).
//!
//! Non portado: `WelcomeSubscription` e "Reset Onboarding" (só Dokploy Cloud tras pagar).

use std::rc::Rc;

use chrono::{DateTime, Local, Utc};
use dokploy_api::routers::server;
use dokploy_api::schema::server::Server;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::actions::show_server_actions;
use super::connect_server::ConnectSession;
use super::security::show_server_security;
use super::ui::{self, fetch, with_tooltip};
use super::{OnChange, delete_server_modal, handle_servers, setup_server, show_monitoring_modal};
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{self, Lucide, icon};
use crate::components::ui::card;
use crate::globals::{color, radius};
use crate::router::{self, Route, Settings};
use crate::utils::session;

/// `format(new Date(createdAt), "PPp")` (en-US): "Sep 1, 2026, 9:22 AM".
fn format_ppp(created_at: &str) -> String {
    DateTime::parse_from_rfc3339(created_at)
        .map(|d| d.with_timezone(&Utc).with_timezone(&Local).format("%b %-d, %Y, %-I:%M %p").to_string())
        .unwrap_or_else(|_| created_at.to_string())
}

pub struct ShowServers {
    /// `None` mentres `server.all` está pendente.
    servers: Option<Vec<Server>>,
    /// `useConnectServer`: vive aquí para sobrevivir ao peche do diálogo.
    connect: Entity<ConnectSession>,
    _session: Subscription,
}

impl ShowServers {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let weak = cx.entity().downgrade();
        let connect = cx.new(|_| {
            ConnectSession::new(Rc::new(move |cx| {
                weak.update(cx, |this, cx| this.refetch(cx)).ok();
            }))
        });
        let mut this = Self {
            servers: None,
            connect,
            _session: cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
        };
        this.refetch(cx);
        this
    }

    fn refetch(&mut self, cx: &mut Context<Self>) {
        fetch(cx, |c| async move { server::all(&c).await }, |this: &mut Self, r, _| {
            this.servers = Some(r.unwrap_or_default());
        });
    }

    /// `utils.server.all.invalidate()` para os diálogos.
    fn on_change(&self, cx: &mut Context<Self>) -> OnChange {
        let weak = cx.entity().downgrade();
        Rc::new(move |_, cx| {
            weak.update(cx, |this, cx| this.refetch(cx)).ok();
        })
    }

    fn create_button(&self, cx: &mut Context<Self>) -> Button {
        let connect = self.connect.clone();
        let on_change = self.on_change(cx);
        Button::new("create-server")
            .on_click(move |_, window, cx| {
                handle_servers::open(None, Some(connect.clone()), on_change.clone(), window, cx)
            })
            .child(icon(Lucide::Plus))
            .child("Create Server")
    }

    fn server_card(&self, ix: usize, server: &Server, cx: &mut Context<Self>) -> Div {
        let s = session::session(cx);
        let s = s.read(cx);
        let (is_cloud, permissions) = (s.is_cloud, s.permissions.clone());
        let is_owner = s.auth.as_ref().is_some_and(|a| a.role == "owner");
        let is_active = server.server_status == "active";
        let is_build = server.is_build();
        let has_key = server.ssh_key_id.is_some();
        let on_change = self.on_change(cx);
        let id = server.server_id.clone();

        let status_badge = is_cloud.then(|| {
            if is_active {
                badge(BadgeVariant::Default, server.server_status.clone()).into_any_element()
            } else {
                div()
                    .id(("server-status", ix))
                    .tooltip(|window, cx| {
                        Tooltip::new(
                            "This server is deactivated due to lack of payment. Please pay your invoice to reactivate it. If you think this is an error, please contact support.",
                        )
                        .build(window, cx)
                    })
                    .child(badge(BadgeVariant::Destructive, server.server_status.clone()))
                    .into_any_element()
            }
        });

        let detail = |glyph: Lucide, label: &'static str, value: AnyElement| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_sm()
                .child(icon(glyph).text_color(color::muted_foreground()))
                .child(div().text_color(color::muted_foreground()).child(label))
                .child(value)
        };
        let medium = |text: String| div().font_weight(FontWeight::MEDIUM).child(text).into_any_element();
        let icon_button = |name: &'static str, glyph: Lucide| {
            Button::new(SharedString::from(format!("{name}-{ix}")))
                .variant(Variant::Outline)
                .size(Size::IconSm)
                .child(icon(glyph))
        };

        let actions = is_active.then(|| {
            let mut row = div().flex().items_center().gap_2().w_full();
            if has_key && permissions.can("server", "terminal") {
                row = row.child(with_tooltip(
                    ("tip-terminal", ix),
                    "Terminal",
                    icon_button("server-terminal", Lucide::Terminal).on_click({
                        let id = id.clone();
                        move |_, window, cx| {
                            crate::components::dashboard::settings::web_server::terminal_modal::open(
                                Some(id.clone()),
                                window,
                                cx,
                            )
                        }
                    }),
                ));
            }
            if has_key && permissions.can("server", "read") {
                let id = id.clone();
                row = row.child(with_tooltip(
                    ("tip-security", ix),
                    "Security",
                    icon_button("server-security", Lucide::ShieldCheck)
                        .on_click(move |_, window, cx| show_server_security::open(id.clone(), window, cx)),
                ));
            }
            {
                let (id, on_change) = (id.clone(), on_change.clone());
                row = row.child(with_tooltip(
                    ("tip-edit", ix),
                    "Edit Server",
                    icon_button("server-edit", Lucide::Pencil).on_click(move |_, window, cx| {
                        handle_servers::open(Some(id.clone()), None, on_change.clone(), window, cx)
                    }),
                ));
            }
            if has_key && !is_build {
                let id = id.clone();
                row = row.child(with_tooltip(
                    ("tip-actions", ix),
                    "Web Server Actions",
                    icon_button("server-actions", Lucide::Activity)
                        .on_click(move |_, window, cx| show_server_actions::open(id.clone(), window, cx)),
                ));
            }
            if is_cloud && has_key && !is_build {
                let url = format!("http://{}:{}/metrics", server.ip_address, server.metrics_config.server.port);
                let token = server.metrics_config.server.token.clone();
                row = row.child(with_tooltip(
                    ("tip-monitoring", ix),
                    "Monitoring",
                    icon_button("server-monitoring", Lucide::ChartBarBig).on_click(move |_, window, cx| {
                        show_monitoring_modal::open(url.clone(), token.clone(), window, cx)
                    }),
                ));
            }
            row = row.child(div().flex_1());
            let destructive = |name: &'static str| {
                Button::new(SharedString::from(format!("{name}-{ix}")))
                    .variant(Variant::Ghost)
                    .size(Size::IconSm)
                    .text_color(color::destructive())
                    .child(icon::trash_2())
            };
            if is_owner && server.is_cloud_server {
                row = row.child(with_tooltip(
                    ("tip-cloud-server", ix),
                    "Cloud Server: terminate it in Billing → Cloud Servers",
                    destructive("server-cloud-delete").on_click(|_, window, cx| {
                        router::navigate(Route::Settings(Settings::CloudServers), window, cx)
                    }),
                ));
            }
            if permissions.can("server", "delete") && !server.is_cloud_server {
                let (id, name, on_change) = (id.clone(), server.name.clone(), on_change.clone());
                row = row.child(with_tooltip(
                    ("tip-delete", ix),
                    "Delete Server",
                    destructive("server-delete").on_click(move |_, window, cx| {
                        delete_server_modal::open(id.clone(), name.clone(), on_change.clone(), window, cx)
                    }),
                ));
            }

            div()
                .flex()
                .flex_col()
                .gap_2()
                .pt_3()
                .mt_auto()
                .border_t_1()
                .border_color(color::border())
                .child(
                    div().flex().items_center().gap_2().w_full().child(
                        with_tooltip(
                            ("tip-setup", ix),
                            "Setup Server · Configure and initialize your server with Docker, Traefik, and other essential services",
                            setup_server::default_trigger(("setup-server", ix), id.clone(), on_change.clone()),
                        )
                        .w_full(),
                    ),
                )
                .child(row)
        });

        // `Card className="relative hover:shadow-lg flex flex-col bg-transparent"`
        div()
            .flex()
            .flex_col()
            .rounded(radius::xl())
            .border_1()
            .border_color(color::alpha(color::foreground(), 0.1))
            .text_sm()
            .hover(|s| s.shadow_lg())
            .child(
                // `CardHeader className="pb-3"`
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .p_6()
                    .pb_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .child(icon(Lucide::Server).size_5().flex_shrink_0().text_color(color::muted_foreground()))
                            .child(div().text_lg().font_weight(FontWeight::MEDIUM).truncate().min_w_0().child(server.name.clone())),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .mt_2()
                            .children(status_badge)
                            .child(badge(
                                if is_build { BadgeVariant::Secondary } else { BadgeVariant::Default },
                                server.server_type.clone(),
                            )),
                    ),
            )
            .child(
                // `CardContent className="space-y-3 flex-1 flex flex-col"`
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap_3()
                    .p_6()
                    .pt_0()
                    .child(
                        detail(Lucide::Network, "IP:", badge(BadgeVariant::Outline, server.ip_address.clone()).into_any_element())
                            .child(div().text_color(color::muted_foreground()).child("Port:"))
                            .child(medium(server.port.to_string())),
                    )
                    .child(detail(Lucide::User, "User:", medium(server.username.clone())))
                    .child(detail(Lucide::Key, "SSH Key:", medium(if has_key { "Yes".into() } else { "No".into() })))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .pt_2()
                            .border_t_1()
                            .border_color(color::border())
                            .child(icon(Lucide::Clock).text_color(color::muted_foreground()))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(color::muted_foreground())
                                    .child(format!("Created {}", format_ppp(&server.created_at))),
                            ),
                    )
                    .children(actions),
            )
    }
}

impl Render for ShowServers {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let can_create = session::session(cx).read(cx).permissions.can("server", "create");
        let min_h = window.viewport_size().height * 0.25;

        let content = match &self.servers {
            None => div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .min_h(min_h)
                .text_sm()
                .text_color(color::muted_foreground())
                .child("Loading...")
                .child(ui::spinner("servers-loading")),
            Some(servers) if servers.is_empty() => div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .min_h(min_h)
                .child(icon(Lucide::Server).size_8().text_color(color::muted_foreground()))
                .child(
                    div()
                        .text_base()
                        .text_color(color::muted_foreground())
                        .child("Start adding servers to deploy your applications remotely."),
                )
                .when(can_create, |el| el.child(self.create_button(cx))),
            Some(servers) => {
                let servers = servers.clone();
                let cols = if window.viewport_size().width > px(1280.) { 3 } else { 2 };
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .min_h(min_h)
                    .child(
                        div()
                            .grid()
                            .grid_cols(cols)
                            .gap_4()
                            .children(servers.iter().enumerate().map(|(i, s)| self.server_card(i, s, cx))),
                    )
                    .when(can_create, |el| {
                        el.child(div().flex().w_full().justify_end().mt_4().child(self.create_button(cx)))
                    })
            }
        };

        div().w_full().child(
            card::card()
                .h_full()
                .p_2p5()
                .w_full()
                .max_w(px(1024.))
                .mx_auto()
                .child(
                    card::inner()
                        .child(
                            card::card_header()
                                .child(
                                    div()
                                        .flex()
                                        .gap_2()
                                        .items_center()
                                        .text_xl()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(icon(Lucide::Server).size_6().text_color(color::muted_foreground()))
                                        .child("Servers"),
                                )
                                .child(card::description("Add servers to deploy your applications remotely.")),
                        )
                        .child(
                            div()
                                .px_6()
                                .py_8()
                                .border_t_1()
                                .border_color(color::border())
                                .child(content),
                        ),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn ppp_keeps_unparseable_dates() {
        assert_eq!(super::format_ppp("nope"), "nope");
        assert!(super::format_ppp("2026-09-01T09:22:39.420Z").contains("2026"));
    }
}
