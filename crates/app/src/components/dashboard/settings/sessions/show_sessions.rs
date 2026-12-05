//! ≈ `components/dashboard/settings/sessions/show-sessions.tsx` (`ShowSessions`): as sesións
//! (as propias ou, se es owner, as de toda a organización), con filtros, orde, paxinación e
//! "Revoke Session".
//!
//! Coa API key non hai sesión propia, así que ningunha sae como "Current".

use std::cmp::Ordering;

use chrono::{DateTime, Local, Utc};
use dokploy_api::routers::user;
use dokploy_api::schema::overview::parse_date;
use dokploy_api::schema::user::SessionRow;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::settings::shell;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::dialog_action;
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::select::{Select, SelectEvent};
use crate::components::ui::table::{self, Column};
use crate::components::ui::{input, sonner};
use crate::globals::{color, radius};
use crate::utils::api::{self, Remote};
use crate::utils::session;

const PAGE_SIZE: usize = 10;

/// `parseUserAgent`
pub fn parse_user_agent(ua: &str) -> String {
    if ua.contains("Chrome/") && !ua.contains("Edg/") {
        return "Chrome".into();
    }
    if ua.contains("Edg/") {
        return "Edge".into();
    }
    if ua.contains("Firefox/") {
        return "Firefox".into();
    }
    if ua.contains("Safari/") && !ua.contains("Chrome/") {
        return "Safari".into();
    }
    if ua.contains("curl/") || ua.contains("wget/") {
        return "CLI".into();
    }
    let head: String = ua.chars().take(40).collect();
    if ua.chars().count() > 40 { format!("{head}...") } else { head }
}

/// `format(date, "MMM d, HH:mm")`
fn short_date(date: DateTime<Utc>) -> String {
    date.with_timezone(&Local).format("%b %-d, %H:%M").to_string()
}

fn is_expired(s: &SessionRow) -> bool {
    parse_date(&s.expires_at).is_some_and(|d| d <= Utc::now())
}

fn device(s: &SessionRow) -> String {
    s.user_agent.as_deref().map(parse_user_agent).unwrap_or_default()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortKey {
    User,
    Ip,
    Device,
    Status,
    CreatedAt,
    ExpiresAt,
}

fn compare(a: &SessionRow, b: &SessionRow, key: SortKey) -> Ordering {
    let date = |s: &str| parse_date(s).map_or(0, |d| d.timestamp_millis());
    match key {
        SortKey::User => {
            let name = |s: &SessionRow| {
                format!(
                    "{} {} {}",
                    s.first_name.as_deref().unwrap_or("null"),
                    s.last_name.as_deref().unwrap_or("null"),
                    s.email
                )
            };
            name(a).cmp(&name(b))
        }
        SortKey::Ip => a.ip_address.cmp(&b.ip_address),
        SortKey::Device => device(a).cmp(&device(b)),
        SortKey::Status => is_expired(a).cmp(&is_expired(b)),
        SortKey::CreatedAt => date(&a.created_at).cmp(&date(&b.created_at)),
        SortKey::ExpiresAt => date(&a.expires_at).cmp(&date(&b.expires_at)),
    }
}

pub struct ShowSessions {
    sessions: Remote<Vec<SessionRow>>,
    search: Entity<InputState>,
    status: Entity<Select>,
    user_filter: Entity<Select>,
    sort: (SortKey, bool),
    page: usize,
    revoking: bool,
    members_loaded: bool,
    _subscriptions: Vec<Subscription>,
}

impl ShowSessions {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = input::state("Search by IP, device...", window, cx);
        let status = cx.new(|_| {
            Select::new("all", 150.)
                .placeholder("Status")
                .options([("all", "All statuses"), ("active", "Active"), ("expired", "Expired")])
        });
        let user_filter = cx.new(|_| Select::new("all", 200.).placeholder("User").options([("all", "All users")]));
        let session = session::session(cx);
        let subs = vec![
            cx.subscribe(&search, |this, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    this.page = 0;
                    cx.notify();
                }
            }),
            cx.subscribe(&status, |this, _, _: &SelectEvent, cx| {
                this.page = 0;
                cx.notify();
            }),
            cx.subscribe(&user_filter, |this, _, _: &SelectEvent, cx| {
                this.page = 0;
                cx.notify();
            }),
            cx.observe(&session, |this, _, cx| {
                this.load_members(cx);
                cx.notify();
            }),
        ];
        let mut this = Self {
            sessions: Remote::Loading,
            search,
            status,
            user_filter,
            sort: (SortKey::CreatedAt, true),
            page: 0,
            revoking: false,
            members_loaded: false,
            _subscriptions: subs,
        };
        this.refetch(cx);
        this.load_members(cx);
        this
    }

    fn refetch(&mut self, cx: &mut Context<Self>) {
        let request = api::call(cx, |c| async move { user::list_sessions(&c).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.sessions = result.into();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `api.user.all.useQuery(undefined, { enabled: isOwner })` para o filtro de usuario.
    fn load_members(&mut self, cx: &mut Context<Self>) {
        let is_owner = session::session(cx).read(cx).auth.as_ref().is_some_and(|a| a.role == "owner");
        if self.members_loaded || !is_owner {
            return;
        }
        self.members_loaded = true;
        let request = api::call(cx, |c| async move { user::all(&c).await });
        let select = self.user_filter.clone();
        cx.spawn(async move |_, cx| {
            if let Ok(members) = request.await {
                select.update(cx, |s, cx| {
                        let mut options = vec![("all".to_string(), "All users".to_string())];
                        options.extend(members.into_iter().map(|m| {
                            let label = format!(
                                "{} {} ({})",
                                m.user.first_name.unwrap_or_default(),
                                m.user.last_name.unwrap_or_default(),
                                m.user.email
                            );
                            (m.user.id, label)
                        }));
                        s.set_options(options, cx);
                    });
            }
        })
        .detach();
    }

    fn revoke(&mut self, session_id: String, cx: &mut Context<Self>) {
        self.revoking = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { user::revoke_session(&c, &session_id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.revoking = false;
                match result {
                    Ok(()) => {
                        sonner::success("Session revoked successfully", None, cx);
                        this.refetch(cx);
                    }
                    Err(err) => {
                        sonner::error(shell::error_message(&err), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn filtered(&self, list: &[SessionRow], is_owner: bool, cx: &App) -> Vec<SessionRow> {
        let status = self.status.read(cx).value().to_string();
        let user_id = self.user_filter.read(cx).value().to_string();
        let query = self.search.read(cx).value().trim().to_lowercase();
        let mut rows: Vec<SessionRow> = list
            .iter()
            .filter(|s| match status.as_str() {
                "expired" => is_expired(s),
                "active" => !is_expired(s),
                _ => true,
            })
            .filter(|s| !is_owner || user_id == "all" || s.user_id == user_id)
            .filter(|s| {
                query.is_empty()
                    || [s.ip_address.clone(), s.user_agent.as_deref().map(parse_user_agent)]
                        .into_iter()
                        .flatten()
                        .any(|f| f.to_lowercase().contains(&query))
            })
            .cloned()
            .collect();
        let (key, desc) = self.sort;
        rows.sort_by(|a, b| {
            let ord = compare(a, b, key);
            if desc { ord.reverse() } else { ord }
        });
        rows
    }

    /// `SortableHeader`: `Button variant="ghost" size="sm" className="-ml-3 h-8"` co `ArrowUpDown`.
    fn sortable(&self, key: SortKey, title: &'static str, cx: &mut Context<Self>) -> AnyElement {
        Button::new(SharedString::from(format!("sort-{title}")))
            .variant(Variant::Ghost)
            .size(Size::Sm)
            .h_8()
            .ml(px(-12.))
            .on_click(cx.listener(move |this, _, _, cx| {
                // `toggleSorting(getIsSorted() === "asc")`
                let asc = this.sort.0 == key && !this.sort.1;
                this.sort = (key, asc);
                cx.notify();
            }))
            .child(title)
            .child(icon(Lucide::ArrowUpDown).size_3p5().ml_2())
            .into_any_element()
    }
}

impl Render for ShowSessions {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_owner = session::session(cx).read(cx).auth.as_ref().is_some_and(|a| a.role == "owner");
        let wide = f32::from(window.viewport_size().width);
        let (md, lg) = (wide >= 768., wide >= 1024.);

        let body = match &self.sessions {
            Remote::Loading => shell::loading(px(240.)).into_any_element(),
            Remote::Failed(err) => alert_block(AlertType::Error, err.clone()).into_any_element(),
            Remote::Ready(list) if list.is_empty() => {
                shell::empty(Lucide::Smartphone, "No sessions found", px(240.)).into_any_element()
            }
            Remote::Ready(list) => {
                let rows = self.filtered(list, is_owner, cx);
                let page_count = rows.len().div_ceil(PAGE_SIZE);
                let page = self.page.min(page_count.saturating_sub(1));
                let mut columns = vec![Column::flex(3.)];
                if md {
                    columns.push(Column::flex(1.5));
                }
                if lg {
                    columns.push(Column::flex(1.5));
                }
                columns.extend([Column::flex(1.), Column::flex(1.2), Column::flex(1.2), Column::fixed(90.).right()]);

                let mut head = vec![self.sortable(SortKey::User, "User", cx)];
                if md {
                    head.push(self.sortable(SortKey::Ip, "IP Address", cx));
                }
                if lg {
                    head.push(self.sortable(SortKey::Device, "Device", cx));
                }
                head.extend([
                    self.sortable(SortKey::Status, "Status", cx),
                    self.sortable(SortKey::CreatedAt, "Active Since", cx),
                    self.sortable(SortKey::ExpiresAt, "Expires", cx),
                    div().w_full().flex().justify_end().child("Actions").into_any_element(),
                ]);
                let header = table::column_header(&columns, head);

                let page_rows: Vec<SessionRow> = rows.iter().skip(page * PAGE_SIZE).take(PAGE_SIZE).cloned().collect();
                let count = page_rows.len();
                let weak = cx.entity().downgrade();
                let table_rows = page_rows.into_iter().enumerate().map(|(i, s)| {
                    let name = format!(
                        "{} {}",
                        s.first_name.as_deref().unwrap_or(""),
                        s.last_name.as_deref().unwrap_or("")
                    );
                    let user_cell = div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .min_w_0()
                        .child(div().child(name.clone()))
                        .child(div().truncate().text_color(color::muted_foreground()).child(format!("({})", s.email)))
                        .when(s.is_current, |el| el.child(badge(BadgeVariant::Secondary, "Current").ml_1()));
                    let expired = is_expired(&s);
                    let status = if expired {
                        badge(BadgeVariant::Outline, "Expired")
                    } else {
                        badge(BadgeVariant::Green, "Active")
                    };
                    let muted_date = |d: &str| {
                        div()
                            .text_sm()
                            .text_color(color::muted_foreground())
                            .child(parse_date(d).map(short_date).unwrap_or_default())
                            .into_any_element()
                    };
                    let action = if s.is_current {
                        div().into_any_element()
                    } else {
                        let (id, weak) = (s.id.clone(), weak.clone());
                        let description = format!("Force logout for {} ({})?", name, s.email);
                        Button::new(SharedString::from(format!("revoke-{}", s.id)))
                            .variant(Variant::Ghost)
                            .size(Size::IconSm)
                            .size_8()
                            .disabled(self.revoking)
                            .on_click(move |_, window, cx| {
                                let (id, weak) = (id.clone(), weak.clone());
                                dialog_action::confirm(window, cx, "Revoke Session", description.clone(), move |_, cx| {
                                    let id = id.clone();
                                    weak.update(cx, |this, cx| this.revoke(id, cx)).ok();
                                });
                            })
                            .child(icon(Lucide::LogOut).text_color(color::red_500()))
                            .into_any_element()
                    };
                    let mut cells = vec![user_cell.into_any_element()];
                    if md {
                        cells.push(
                            div()
                                .font_family("monospace")
                                .text_sm()
                                .child(s.ip_address.clone().filter(|ip| !ip.is_empty()).unwrap_or("-".into()))
                                .into_any_element(),
                        );
                    }
                    if lg {
                        let d = device(&s);
                        cells.push(
                            div()
                                .truncate()
                                .text_sm()
                                .text_color(color::muted_foreground())
                                .child(if d.is_empty() { "-".to_string() } else { d })
                                .into_any_element(),
                        );
                    }
                    cells.extend([
                        status.into_any_element(),
                        muted_date(&s.created_at),
                        muted_date(&s.expires_at),
                        div().w_full().flex().justify_end().child(action).into_any_element(),
                    ]);
                    table::column_row(("session-row", i), &columns, cells, i + 1 == count)
                });

                let table_body = if count == 0 {
                    table::full_row(
                        div()
                            .h_24()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(color::muted_foreground())
                            .child("No sessions match your filters."),
                    )
                    .into_any_element()
                } else {
                    div().flex().flex_col().children(table_rows).into_any_element()
                };

                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(input::input(&self.search, px(320.)))
                            .child(self.status.clone())
                            .when(is_owner, |el| el.child(self.user_filter.clone())),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .rounded(radius::md())
                            .border_1()
                            .border_color(color::border())
                            .overflow_hidden()
                            .child(header)
                            .child(table_body),
                    )
                    .when(page_count > 1, |el| {
                        el.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap_4()
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(color::muted_foreground())
                                        .child(format!("Page {} of {}", page + 1, page_count)),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .gap_2()
                                        .child(
                                            Button::new("sessions-prev")
                                                .variant(Variant::Outline)
                                                .size(Size::Sm)
                                                .disabled(page == 0)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.page = page.saturating_sub(1);
                                                    cx.notify();
                                                }))
                                                .child("Previous"),
                                        )
                                        .child(
                                            Button::new("sessions-next")
                                                .variant(Variant::Outline)
                                                .size(Size::Sm)
                                                .disabled(page + 1 >= page_count)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.page = page + 1;
                                                    cx.notify();
                                                }))
                                                .child("Next"),
                                        ),
                                ),
                        )
                    })
                    .into_any_element()
            }
        };

        // `max-w-6xl` (72rem).
        shell::settings_card(
            rems(72.),
            div()
                .flex()
                .flex_col()
                .child(shell::header(
                    Lucide::Smartphone,
                    "Sessions",
                    if is_owner {
                        "Manage active sessions across your organization. Revoke sessions to force logout."
                    } else {
                        "Manage your active sessions. Revoke sessions to force logout."
                    },
                ))
                .child(shell::content().gap_4().child(body)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::parse_user_agent;

    #[test]
    fn user_agents_like_dokploy() {
        assert_eq!(parse_user_agent("Mozilla/5.0 (X11) Chrome/158.0.0.0 Safari/537.36"), "Chrome");
        assert_eq!(parse_user_agent("Mozilla/5.0 Chrome/1 Edg/1"), "Edge");
        assert_eq!(parse_user_agent("Mozilla/5.0 Firefox/120.0"), "Firefox");
        assert_eq!(parse_user_agent("Mozilla/5.0 Version/17 Safari/605"), "Safari");
        assert_eq!(parse_user_agent("curl/8.0"), "CLI");
        assert_eq!(parse_user_agent("dokploy-desk/0.1.0"), "dokploy-desk/0.1.0");
    }
}
