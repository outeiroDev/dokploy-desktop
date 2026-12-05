//! ≈ `security/activity-tab.tsx`: sesións SSH activas, últimos logins e as IPs con máis
//! intentos fallidos (con busca e paxinación de 10 en 10).

use dokploy_api::routers::server_security;
use dokploy_api::schema::server_security::ServerActivity;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Query;
use super::section_header::{error_state, loading_state, section_header};
use super::session_actions::{Session, session_actions};
use crate::components::dashboard::application::form;
use crate::components::dashboard::settings::servers::ui::{self, bordered, fetch};
use crate::components::ui::badge;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::components::ui::table::{self, Column};
use crate::globals::color;

const FAILED_LOGINS_PAGE_SIZE: usize = 10;

const SESSION_COLUMNS: [Column; 5] = [
    Column::flex(1.),
    Column::flex(1.),
    Column::flex(1.4),
    Column::flex(1.2),
    Column::flex(2.2).right(),
];
const LOGIN_COLUMNS: [Column; 3] = [Column::flex(1.), Column::flex(1.2), Column::flex(1.6)];
const FAILED_COLUMNS: [Column; 2] = [Column::flex(2.), Column::flex(1.).right()];

pub struct ActivityTab {
    server_id: String,
    can_edit: bool,
    query: Query<ServerActivity>,
    failed_search: Entity<InputState>,
    failed_page: usize,
    disconnecting: bool,
    _sub: Subscription,
}

impl ActivityTab {
    pub fn new(server_id: String, can_edit: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let failed_search = form::input_state("Search IP", window, cx);
        let sub = cx.subscribe(&failed_search, |this, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                this.failed_page = 0;
                cx.notify();
            }
        });
        let mut this = Self {
            server_id,
            can_edit,
            query: Query::default(),
            failed_search,
            failed_page: 0,
            disconnecting: false,
            _sub: sub,
        };
        this.refetch(cx);
        this
    }

    fn refetch(&mut self, cx: &mut Context<Self>) {
        self.query.refetching = self.query.data.is_some() || self.query.error.is_some();
        let id = self.server_id.clone();
        fetch(cx, move |c| async move { server_security::activity(&c, &id).await }, |this: &mut Self, r, _| {
            this.query.set(r)
        });
    }

    /// `disconnect.mutateAsync({ serverId, terminal, banIp })` + `onDisconnected`.
    pub fn disconnect(&mut self, terminal: String, ban_ip: Option<String>, cx: &mut Context<Self>) {
        self.disconnecting = true;
        let id = self.server_id.clone();
        let ip = ban_ip.clone();
        fetch(
            cx,
            move |c| async move { server_security::disconnect_session(&c, &id, &terminal, ip.as_deref()).await },
            move |this: &mut Self, r, cx| {
                this.disconnecting = false;
                match r {
                    Ok(()) => {
                        sonner::success(
                            match &ban_ip {
                                Some(ip) => format!("Session disconnected and {ip} banned"),
                                None => "Session disconnected".into(),
                            },
                            None,
                            cx,
                        );
                        this.refetch(cx);
                    }
                    Err(err) => {
                        sonner::error(ui::message(&err), cx);
                    }
                }
            },
        );
        cx.notify();
    }
}

/// `Stat`: `rounded-lg border p-4`, etiqueta en maiúsculas e o número grande.
fn stat(label: String, value: i64) -> Div {
    bordered()
        .child(div().text_xs().text_color(color::muted_foreground()).child(label.to_uppercase()))
        .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).child(ui::locale_number(value)))
}

fn empty_row(label: &'static str) -> AnyElement {
    table::full_row(div().text_center().text_color(color::muted_foreground()).child(label)).into_any_element()
}

fn heading(text: String) -> Div {
    div().text_sm().font_weight(FontWeight::SEMIBOLD).child(text)
}

fn headers(columns: &[Column], labels: &[&'static str]) -> Div {
    table::column_header(columns, labels.iter().map(|l| l.into_any_element()).collect())
}

impl Render for ActivityTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let refetching = self.query.refetching;
        if let Some(err) = self.query.error.clone() {
            return error_state(err, refetching, cx.listener(|this, _, _, cx| {
                this.refetch(cx);
                cx.notify();
            }))
            .into_any_element();
        }
        let Some(data) = self.query.data.clone() else {
            return loading_state("Reading login activity...").into_any_element();
        };

        let window_label = if data.failed_logins_window == "logFile" { "recent log" } else { "24h" };
        let search = self.failed_search.read(cx).value().trim().to_string();
        let filtered: Vec<_> = data
            .failed_logins
            .iter()
            .filter(|s| search.is_empty() || s.ip.contains(&search))
            .cloned()
            .collect();
        let page_count = filtered.len().div_ceil(FAILED_LOGINS_PAGE_SIZE).max(1);
        let page = self.failed_page.min(page_count - 1);
        let paged: Vec<_> = filtered
            .iter()
            .skip(page * FAILED_LOGINS_PAGE_SIZE)
            .take(FAILED_LOGINS_PAGE_SIZE)
            .cloned()
            .collect();

        // Sesións activas.
        let tab = cx.entity().downgrade();
        let sessions: Vec<AnyElement> = if data.active_sessions.is_empty() {
            vec![empty_row("No active sessions")]
        } else {
            let n = data.active_sessions.len();
            data.active_sessions
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let is_panel = s.from.as_ref().is_some_and(|f| data.panel_ips.contains(f));
                    let session = Session {
                        terminal: s.terminal.clone(),
                        user: s.user.clone(),
                        from: s.from.clone(),
                        is_panel_session: is_panel,
                    };
                    table::column_row(
                        ("session-row", i),
                        &SESSION_COLUMNS,
                        vec![
                            div().child(s.user.clone()).into_any_element(),
                            div().child(s.terminal.clone()).into_any_element(),
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .font_family("monospace")
                                .text_xs()
                                .child(s.from.clone().unwrap_or_else(|| "local".into()))
                                .when(is_panel, |el| el.child(badge::blue("Dokploy")))
                                .into_any_element(),
                            div().child(s.since.clone()).into_any_element(),
                            session_actions(i, session, self.can_edit, self.disconnecting, tab.clone()).into_any_element(),
                        ],
                        i + 1 == n,
                    )
                    .into_any_element()
                })
                .collect()
        };

        let logins: Vec<AnyElement> = if data.recent_logins.is_empty() {
            vec![empty_row("No login history available")]
        } else {
            let n = data.recent_logins.len();
            data.recent_logins
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    table::column_row(
                        ("login-row", i),
                        &LOGIN_COLUMNS,
                        vec![
                            div().child(l.user.clone()).into_any_element(),
                            div().font_family("monospace").text_xs().child(l.from.clone()).into_any_element(),
                            div().text_xs().child(l.when.clone()).into_any_element(),
                        ],
                        i + 1 == n,
                    )
                    .into_any_element()
                })
                .collect()
        };

        let failed: Vec<AnyElement> = if filtered.is_empty() {
            vec![empty_row(if data.failed_logins.is_empty() { "No failed logins" } else { "No matches" })]
        } else {
            let n = paged.len();
            paged
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    table::column_row(
                        ("failed-row", i),
                        &FAILED_COLUMNS,
                        vec![
                            div().font_family("monospace").text_xs().child(s.ip.clone()).into_any_element(),
                            div().child(ui::locale_number(s.attempts)).into_any_element(),
                        ],
                        i + 1 == n,
                    )
                    .into_any_element()
                })
                .collect()
        };

        let pagination = (filtered.len() > FAILED_LOGINS_PAGE_SIZE).then(|| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .text_xs()
                .text_color(color::muted_foreground())
                .child(format!(
                    "{} IPs · Page {} of {page_count}",
                    ui::locale_number(filtered.len() as i64),
                    page + 1
                ))
                .child(
                    div()
                        .flex()
                        .gap_1()
                        .child(
                            Button::new("failed-prev")
                                .variant(Variant::Outline)
                                .size(Size::IconXs)
                                .disabled(page == 0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.failed_page = page.saturating_sub(1);
                                    cx.notify();
                                }))
                                .child(icon(Lucide::ChevronLeft)),
                        )
                        .child(
                            Button::new("failed-next")
                                .variant(Variant::Outline)
                                .size(Size::IconXs)
                                .disabled(page + 1 >= page_count)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.failed_page = page + 1;
                                    cx.notify();
                                }))
                                .child(icon(Lucide::ChevronRight)),
                        ),
                )
        });

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(section_header(
                "activity-refresh",
                "Activity",
                "Who is connected and recent SSH login attempts.",
                refetching,
                cx.listener(|this, _, _, cx| {
                    this.refetch(cx);
                    cx.notify();
                }),
            ))
            .child(
                div()
                    .grid()
                    .grid_cols(3)
                    .gap_4()
                    .child(stat("Active sessions".into(), data.active_sessions.len() as i64))
                    .child(stat(format!("Failed logins ({window_label})"), data.failed_logins_total))
                    .child(stat(format!("Attacking IPs ({window_label})"), data.failed_logins_unique_ips)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(heading("Active sessions".into()))
                    .child(
                        table::table()
                            .rounded_lg()
                            .child(headers(&SESSION_COLUMNS, &["User", "Terminal", "From", "Since", "Actions"]))
                            .children(sessions),
                    ),
            )
            .child(
                div()
                    .grid()
                    .grid_cols(2)
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(heading("Recent logins".into()))
                            .child(
                                table::table()
                                    .rounded_lg()
                                    .child(headers(&LOGIN_COLUMNS, &["User", "From", "When"]))
                                    .children(logins),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(heading(format!("Top failed login sources ({window_label})")))
                                    .when(!data.failed_logins.is_empty(), |el| {
                                        el.child(
                                            div().w(px(192.)).child(
                                                form::text_input(&self.failed_search)
                                                    .h_8()
                                                    .text_xs()
                                                    .prefix(icon(Lucide::Search).size_3p5().text_color(color::muted_foreground())),
                                            ),
                                        )
                                    }),
                            )
                            .child(
                                table::table()
                                    .rounded_lg()
                                    .child(headers(&FAILED_COLUMNS, &["IP address", "Attempts"]))
                                    .children(failed),
                            )
                            .children(pagination),
                    ),
            )
            .into_any_element()
    }
}
