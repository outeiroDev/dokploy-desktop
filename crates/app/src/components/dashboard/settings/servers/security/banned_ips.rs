//! ≈ `security/banned-ips.tsx`: IPs bloqueadas por Fail2ban, ban manual e unban.

use dokploy_api::routers::server_security;
use dokploy_api::schema::server_security::Fail2banBan;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::form;
use crate::components::dashboard::settings::servers::ui::{self, bordered, fetch};
use crate::components::shared::dialog_action;
use crate::components::ui::badge::{self, Variant as BadgeVariant};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::components::ui::table::{self, Column};
use crate::globals::color;

/// O jail que crea Dokploy para os bans manuais.
const MANUAL_JAIL: &str = "dokploy-manual";

const COLUMNS: [Column; 5] = [
    Column::flex(1.4),
    Column::flex(1.),
    Column::flex(1.4),
    Column::flex(1.4),
    Column::flex(0.8).right(),
];

/// `onChange`: a pestana volve cargar o estado de Fail2ban.
pub enum BannedIpsEvent {
    Changed,
}

pub struct BannedIps {
    server_id: String,
    bans: Vec<Fail2banBan>,
    panel_ips: Vec<String>,
    can_ban_manually: bool,
    can_edit: bool,
    search: Entity<InputState>,
    ip_to_ban: Entity<InputState>,
    banning: bool,
    unbanning: bool,
    _subs: Vec<Subscription>,
}

impl EventEmitter<BannedIpsEvent> for BannedIps {}

impl BannedIps {
    pub fn new(server_id: String, can_edit: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = form::input_state("Search by IP or jail", window, cx);
        let ip_to_ban = form::input_state("IP to ban, e.g. 203.0.113.10", window, cx);
        let subs = vec![
            cx.subscribe(&search, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.subscribe(&ip_to_ban, |_, _, _: &InputEvent, cx| cx.notify()),
        ];
        Self {
            server_id,
            bans: Vec::new(),
            panel_ips: Vec::new(),
            can_ban_manually: false,
            can_edit,
            search,
            ip_to_ban,
            banning: false,
            unbanning: false,
            _subs: subs,
        }
    }

    /// As props que chegan de `Fail2banTab` en cada carga.
    pub fn set_data(&mut self, bans: Vec<Fail2banBan>, panel_ips: Vec<String>, can_ban_manually: bool, cx: &mut Context<Self>) {
        self.bans = bans;
        self.panel_ips = panel_ips;
        self.can_ban_manually = can_ban_manually;
        cx.notify();
    }

    /// `ipError`
    fn ip_error(&self, ip: &str) -> Option<&'static str> {
        if ip.is_empty() {
            None
        } else if !ui::is_ip(ip) {
            Some("Enter a valid IPv4 or IPv6 address")
        } else if self.panel_ips.iter().any(|p| p == ip) {
            Some("This is the Dokploy panel IP")
        } else {
            None
        }
    }

    fn ban(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ip = form::input_value(&self.ip_to_ban, cx);
        self.banning = true;
        let id = self.server_id.clone();
        let request = crate::utils::api::call(cx, {
            let ip = ip.clone();
            move |c| async move { server_security::ban_ip(&c, &id, &ip).await }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.banning = false;
                match result {
                    Ok(()) => {
                        sonner::success(format!("{ip} banned permanently"), None, cx);
                        form::set_input(&this.ip_to_ban, "", window, cx);
                        cx.emit(BannedIpsEvent::Changed);
                    }
                    Err(err) => {
                        sonner::error(ui::message(&err), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn unban(&mut self, jail: String, ip: String, cx: &mut Context<Self>) {
        self.unbanning = true;
        let id = self.server_id.clone();
        let (j, i) = (jail, ip.clone());
        fetch(cx, move |c| async move { server_security::unban_ip(&c, &id, &j, &i).await }, move |this: &mut Self, r, cx| {
            this.unbanning = false;
            match r {
                Ok(()) => {
                    sonner::success(format!("{ip} unbanned"), None, cx);
                    cx.emit(BannedIpsEvent::Changed);
                }
                Err(err) => {
                    sonner::error(ui::message(&err), cx);
                }
            }
        });
        cx.notify();
    }
}

impl Render for BannedIps {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let term = self.search.read(cx).value().trim().to_lowercase();
        let mut sorted = self.bans.clone();
        sorted.sort_by(|a, b| b.banned_at.as_deref().unwrap_or("").cmp(a.banned_at.as_deref().unwrap_or("")));
        let filtered: Vec<_> = sorted
            .into_iter()
            .filter(|b| term.is_empty() || b.ip.contains(&term) || b.jail.contains(&term))
            .collect();
        let ip = form::input_value(&self.ip_to_ban, cx);
        let ip_error = self.ip_error(&ip);
        let can_edit = self.can_edit;
        let this = cx.entity().downgrade();

        let rows: Vec<AnyElement> = if filtered.is_empty() {
            vec![
                table::full_row(
                    div()
                        .text_center()
                        .text_color(color::muted_foreground())
                        .child(if self.bans.is_empty() { "No banned IPs" } else { "No matches" }),
                )
                .into_any_element(),
            ]
        } else {
            let n = filtered.len();
            filtered
                .iter()
                .enumerate()
                .map(|(i, ban)| {
                    let (jail, ip) = (ban.jail.clone(), ban.ip.clone());
                    let description = format!("Remove {} from the {} jail?", ban.ip, ban.jail);
                    let this = this.clone();
                    table::column_row(
                        ("ban-row", i),
                        &COLUMNS,
                        vec![
                            div().font_family("monospace").text_xs().child(ban.ip.clone()).into_any_element(),
                            if ban.jail == MANUAL_JAIL {
                                badge::badge(BadgeVariant::Blue, "Manual").into_any_element()
                            } else {
                                badge::badge(BadgeVariant::Blank, ban.jail.clone()).into_any_element()
                            },
                            div().text_xs().child(ban.banned_at.clone().unwrap_or_else(|| "-".into())).into_any_element(),
                            if ban.permanent {
                                badge::badge(BadgeVariant::Red, "Permanent").into_any_element()
                            } else {
                                div().text_xs().child(ban.expires_at.clone().unwrap_or_else(|| "-".into())).into_any_element()
                            },
                            Button::new(("unban", i))
                                .variant(Variant::Ghost)
                                .size(Size::Sm)
                                .disabled(!can_edit || self.unbanning)
                                .on_click(move |_, window, cx| {
                                    let (this, jail, ip) = (this.clone(), jail.clone(), ip.clone());
                                    dialog_action::confirm(window, cx, "Unban IP", description.clone(), move |_, cx| {
                                        let (jail, ip) = (jail.clone(), ip.clone());
                                        this.update(cx, |this, cx| this.unban(jail, ip, cx)).ok();
                                    });
                                })
                                .child("Unban")
                                .into_any_element(),
                        ],
                        i + 1 == n,
                    )
                    .into_any_element()
                })
                .collect()
        };

        let ban_this = this.clone();
        bordered()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Banned IPs")
                                    .child(div().text_color(color::muted_foreground()).child(format!("({})", self.bans.len()))),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(color::muted_foreground())
                                    .child("IPs banned manually are blocked on every port until you unban them."),
                            ),
                    )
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
                                    .child(
                                        div().w(px(256.)).child(
                                            form::text_input(&self.ip_to_ban)
                                                .disabled(!can_edit || !self.can_ban_manually),
                                        ),
                                    )
                                    .child(
                                        Button::new("ban-ip")
                                            .variant(Variant::Destructive)
                                            .loading(self.banning)
                                            .disabled(!can_edit || ip.is_empty() || ip_error.is_some() || !self.can_ban_manually)
                                            .on_click(move |_, window, cx| {
                                                let this = ban_this.clone();
                                                dialog_action::confirm(
                                                    window,
                                                    cx,
                                                    "Ban IP permanently",
                                                    format!("{ip} will be blocked on every port of this server until you unban it."),
                                                    move |window, cx| {
                                                        this.update(cx, |this, cx| this.ban(window, cx)).ok();
                                                    },
                                                );
                                            })
                                            .when(!self.banning, |b| b.child(icon(Lucide::Ban)))
                                            .child("Ban IP"),
                                    ),
                            )
                            .when_some(ip_error, |el, e| {
                                el.child(div().text_xs().text_color(color::destructive()).child(e))
                            })
                            .when(!self.can_ban_manually, |el| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .text_color(color::muted_foreground())
                                        .child("Click \"Save configuration\" above to enable manual bans."),
                                )
                            }),
                    ),
            )
            .when(!self.bans.is_empty(), |el| {
                el.child(
                    form::text_input(&self.search)
                        .prefix(icon(Lucide::Search).text_color(color::muted_foreground())),
                )
            })
            .child(
                div().id("banned-ips-scroll").max_h(px(384.)).overflow_y_scroll().child(
                    table::table()
                        .rounded_lg()
                        .child(table::column_header(
                            &COLUMNS,
                            ["IP address", "Source", "Banned at", "Expires", "Actions"]
                                .into_iter()
                                .map(|h| h.into_any_element())
                                .collect(),
                        ))
                        .children(rows),
                ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(color::muted_foreground())
                    .child("Times are shown in the server's timezone."),
            )
    }
}
