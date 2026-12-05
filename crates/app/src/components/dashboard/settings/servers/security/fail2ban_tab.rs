//! ≈ `security/fail2ban-tab.tsx`: estado de Fail2ban, a súa configuración (instalala se
//! falta), as IPs bloqueadas e os jails.

use std::collections::HashMap;

use dokploy_api::routers::server_security;
use dokploy_api::schema::server_security::Fail2banStatus;
use gpui_kit::component::input::{InputState, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Query;
use super::banned_ips::{BannedIps, BannedIpsEvent};
use super::section_header::{error_state, loading_state, section_header};
use crate::components::dashboard::application::form;
use crate::components::dashboard::settings::servers::ui::{self, bordered};
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::Button;
use crate::components::ui::select::{Select, SelectEvent};
use crate::components::ui::table::{self, Column};
use crate::components::ui::{sonner, switch};
use crate::globals::color;

const JAIL_COLUMNS: [Column; 4] = [Column::flex(1.4), Column::flex(1.), Column::flex(1.), Column::flex(1.)];

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Field {
    MaxRetry,
    FindTime,
    BanTime,
    IgnoreIp,
}

pub struct Fail2banTab {
    server_id: String,
    can_edit: bool,
    query: Query<Fail2banStatus>,
    maxretry: Entity<InputState>,
    findtime_minutes: Entity<InputState>,
    bantime_minutes: Entity<InputState>,
    /// `permanentBan`: `temporary` / `permanent`.
    ban_duration: Entity<Select>,
    ignoreip: Entity<TextareaState>,
    errors: HashMap<Field, &'static str>,
    banned: Entity<BannedIps>,
    configuring: bool,
    toggling: bool,
    _subs: Vec<Subscription>,
}

impl Fail2banTab {
    pub fn new(server_id: String, can_edit: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = |value: &str, window: &mut Window, cx: &mut Context<Self>| {
            let state = form::input_state("", window, cx);
            form::set_input(&state, value.to_string(), window, cx);
            state
        };
        let maxretry = input("5", window, cx);
        let findtime_minutes = input("10", window, cx);
        let bantime_minutes = input("60", window, cx);
        let ban_duration = cx.new(|_| {
            Select::new("temporary", 230.).options([("temporary", "Temporary"), ("permanent", "Permanent")])
        });
        let ignoreip = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("e.g. 203.0.113.10 or 198.51.100.0/24")
                .rows(3)
        });
        let banned = cx.new(|cx| BannedIps::new(server_id.clone(), can_edit, window, cx));
        let subs = vec![
            cx.subscribe(&ban_duration, |_, _, _: &SelectEvent, cx| cx.notify()),
            cx.subscribe_in(&banned, window, |this, _, _: &BannedIpsEvent, window, cx| this.refetch(window, cx)),
        ];
        let mut this = Self {
            server_id,
            can_edit,
            query: Query::default(),
            maxretry,
            findtime_minutes,
            bantime_minutes,
            ban_duration,
            ignoreip,
            errors: HashMap::new(),
            banned,
            configuring: false,
            toggling: false,
            _subs: subs,
        };
        this.refetch(window, cx);
        this
    }

    fn refetch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.query.refetching = self.query.data.is_some() || self.query.error.is_some();
        let id = self.server_id.clone();
        let request = crate::utils::api::call(cx, move |c| async move { server_security::fail2ban_status(&c, &id).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                if let Ok(data) = &result {
                    this.reset(data, window, cx);
                }
                this.query.set(result);
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// `form.reset(...)` cos datos do servidor (sen as IPs do panel no whitelist).
    fn reset(&mut self, data: &Fail2banStatus, window: &mut Window, cx: &mut Context<Self>) {
        let config = data.config.clone().unwrap_or_default();
        let bantime = if data.config.is_some() { config.bantime } else { 3600 };
        let permanent = bantime == -1;
        let minutes = |secs: i64| ((secs as f64) / 60.).round() as i64;
        form::set_input(&self.bantime_minutes, if permanent { 60 } else { minutes(bantime) }.to_string(), window, cx);
        let findtime = if data.config.is_some() { config.findtime } else { 600 };
        form::set_input(&self.findtime_minutes, minutes(findtime).to_string(), window, cx);
        let maxretry = if data.config.is_some() { config.maxretry } else { 5 };
        form::set_input(&self.maxretry, maxretry.to_string(), window, cx);
        let ignore = config
            .ignoreip
            .iter()
            .filter(|ip| !data.panel_ips.contains(ip))
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        self.ignoreip.update(cx, |s, cx| s.set_value(ignore, window, cx));
        self.ban_duration
            .update(cx, |s, cx| s.set_value(if permanent { "permanent" } else { "temporary" }, cx));
        let can_ban_manually = data.jails.iter().any(|j| j.name == "dokploy-manual");
        let (bans, panel) = (data.bans.clone(), data.panel_ips.clone());
        self.banned.update(cx, |b, cx| b.set_data(bans, panel, can_ban_manually, cx));
    }

    fn int(&mut self, field: Field, state: &Entity<InputState>, max: i64, cx: &App) -> i64 {
        match form::input_value(state, cx).parse::<i64>() {
            Ok(n) if (1..=max).contains(&n) => n,
            Ok(n) if n < 1 => {
                self.errors.insert(field, "Number must be greater than or equal to 1");
                0
            }
            Ok(_) => {
                self.errors.insert(field, "Number is too big");
                0
            }
            Err(_) => {
                self.errors.insert(field, "Expected number, received nan");
                0
            }
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.errors.clear();
        let permanent = self.ban_duration.read(cx).value().as_ref() == "permanent";
        let (mr, ft, bt) = (self.maxretry.clone(), self.findtime_minutes.clone(), self.bantime_minutes.clone());
        let maxretry = self.int(Field::MaxRetry, &mr, 100, cx);
        let findtime = self.int(Field::FindTime, &ft, 1440, cx);
        let bantime = if permanent { -1 } else { self.int(Field::BanTime, &bt, 525_600, cx) * 60 };
        let ignoreip: Vec<String> = self
            .ignoreip
            .read(cx)
            .value()
            .split_whitespace()
            .map(str::to_string)
            .collect();
        if !ignoreip.iter().all(|ip| ui::is_ip_or_cidr(ip)) {
            self.errors.insert(Field::IgnoreIp, "Each entry must be a valid IP address or CIDR range");
        }
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }
        let installed = self.query.data.as_ref().is_some_and(|d| d.installed);
        self.configuring = true;
        let id = self.server_id.clone();
        let request = crate::utils::api::call(cx, move |c| async move {
            server_security::configure_fail2ban(&c, &id, bantime, findtime * 60, maxretry, &ignoreip).await
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.configuring = false;
                match result {
                    Ok(()) => {
                        sonner::success(
                            if installed { "Fail2ban updated" } else { "Fail2ban installed and enabled" },
                            None,
                            cx,
                        );
                        this.refetch(window, cx);
                    }
                    Err(err) => {
                        let msg = ui::message(&err);
                        sonner::error(if msg.is_empty() { "Error configuring Fail2ban".into() } else { msg }, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn set_enabled(&mut self, enabled: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.toggling = true;
        let id = self.server_id.clone();
        let request =
            crate::utils::api::call(cx, move |c| async move { server_security::set_fail2ban_enabled(&c, &id, enabled).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.toggling = false;
                match result {
                    Ok(()) => {
                        sonner::success(if enabled { "Fail2ban enabled" } else { "Fail2ban disabled" }, None, cx);
                        this.refetch(window, cx);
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

    fn number_field(&self, field: Field, title: Option<&'static str>, state: &Entity<InputState>, desc: Option<&'static str>) -> Div {
        form::item()
            .when_some(title, |el, t| el.child(form::label(t)))
            .child(form::text_input(state).disabled(!self.can_edit))
            .when_some(desc, |el, d| el.child(form::description(d)))
            .when_some(self.errors.get(&field).copied(), |el, e| el.child(form::message(e)))
    }
}

impl Render for Fail2banTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let refetching = self.query.refetching;
        if let Some(err) = self.query.error.clone() {
            return error_state(err, refetching, cx.listener(|this, _, window, cx| this.refetch(window, cx)))
                .into_any_element();
        }
        let Some(data) = self.query.data.clone() else {
            return loading_state("Checking Fail2ban status...").into_any_element();
        };
        let can_edit = self.can_edit;
        let permanent = self.ban_duration.read(cx).value().as_ref() == "permanent";
        let active = data.active;

        let status = bordered()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_sm()
                    .child(div().text_color(color::muted_foreground()).child("Installed"))
                    .child(badge(
                        if data.installed { BadgeVariant::Green } else { BadgeVariant::Red },
                        if data.installed { "Yes" } else { "No" },
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_sm()
                    .child(div().text_color(color::muted_foreground()).child("Service"))
                    .child(badge(
                        if active { BadgeVariant::Green } else { BadgeVariant::Red },
                        if active { "Active" } else { "Inactive" },
                    )),
            )
            .when(data.installed && !data.managed_by_dokploy, |el| {
                el.child(badge(BadgeVariant::Yellow, "Not configured by Dokploy"))
            })
            .when(data.installed, |el| {
                el.child(
                    div()
                        .ml_auto()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(form::label("Enabled"))
                        .child(switch::switch(
                            "fail2ban-enabled",
                            active,
                            !can_edit || self.toggling,
                            cx.listener(move |this, _, window, cx| this.set_enabled(!active, window, cx)),
                        )),
                )
            });

        let panel_note = if data.panel_ips.is_empty() {
            String::new()
        } else {
            format!(" The Dokploy panel ({}) is always whitelisted.", data.panel_ips.join(", "))
        };

        let form_box = bordered()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .grid()
                    .grid_cols(3)
                    .gap_4()
                    .child(self.number_field(Field::MaxRetry, Some("Max retries"), &self.maxretry, Some("Failures before a ban")))
                    .child(self.number_field(
                        Field::FindTime,
                        Some("Find time (minutes)"),
                        &self.findtime_minutes,
                        Some("Window to count failures"),
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                form::item()
                                    .child(form::label("Ban duration"))
                                    .child(div().when(!can_edit, |el| el.occlude()).child(self.ban_duration.clone())),
                            )
                            .child(if permanent {
                                div()
                                    .text_sm()
                                    .text_color(color::muted_foreground())
                                    .child("Banned IPs stay blocked until you unban them.")
                            } else {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().flex_1().child(self.number_field(Field::BanTime, None, &self.bantime_minutes, None)))
                                    .child(div().text_sm().text_color(color::muted_foreground()).child("minutes"))
                            }),
                    ),
            )
            .child(
                form::item()
                    .child(form::label("Whitelisted IPs"))
                    .child(Textarea::new(&self.ignoreip).min_h(px(80.)).font_family("monospace").disabled(!can_edit))
                    .child(form::description(format!(
                        "One IP or CIDR range per line. These are never banned.{panel_note}"
                    )))
                    .when_some(self.errors.get(&Field::IgnoreIp).copied(), |el, e| el.child(form::message(e))),
            )
            .child(
                div().flex().justify_end().child(
                    Button::new("save-fail2ban")
                        .loading(self.configuring)
                        .disabled(!can_edit)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child(if data.installed { "Save configuration" } else { "Install & enable" }),
                ),
            );

        let jails = active.then(|| {
            let rows: Vec<AnyElement> = if data.jails.is_empty() {
                vec![
                    table::full_row(div().text_center().text_color(color::muted_foreground()).child("No active jails"))
                        .into_any_element(),
                ]
            } else {
                let n = data.jails.len();
                data.jails
                    .iter()
                    .enumerate()
                    .map(|(i, j)| {
                        table::column_row(
                            ("jail-row", i),
                            &JAIL_COLUMNS,
                            vec![
                                div().font_weight(FontWeight::MEDIUM).child(j.name.clone()).into_any_element(),
                                div().child(j.currently_failed.to_string()).into_any_element(),
                                div().child(j.currently_banned.to_string()).into_any_element(),
                                div().child(j.total_banned.to_string()).into_any_element(),
                            ],
                            i + 1 == n,
                        )
                        .into_any_element()
                    })
                    .collect()
            };
            table::table()
                .rounded_lg()
                .child(table::column_header(
                    &JAIL_COLUMNS,
                    ["Jail", "Currently failing", "Currently banned", "Total banned"]
                        .into_iter()
                        .map(|h| h.into_any_element())
                        .collect(),
                ))
                .children(rows)
        });

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(section_header(
                "fail2ban-refresh",
                "Fail2ban",
                "Bans IPs that repeatedly fail to authenticate over SSH.",
                refetching,
                cx.listener(|this, _, window, cx| this.refetch(window, cx)),
            ))
            .child(status)
            .child(form_box)
            .when(active, |el| el.child(self.banned.clone()))
            .children(jails)
            .into_any_element()
    }
}

