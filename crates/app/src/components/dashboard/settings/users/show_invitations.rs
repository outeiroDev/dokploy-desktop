//! ≈ `components/dashboard/settings/users/show-invitations.tsx` (`ShowInvitations`).
//!
//! "Cancel Invitation" usa `authClient.organization.cancelInvitation`
//! (`POST /api/auth/organization/cancel-invitation`), que better-auth só acepta con cookie de
//! sesión: non se ofrece. "Remove Invitation" (`organization.removeInvitation`) si.

use std::rc::Rc;

use chrono::Utc;
use dokploy_api::routers::organization;
use dokploy_api::schema::organization::Invitation;
use dokploy_api::schema::overview::parse_date;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::add_invitation::{self, OnDone};
use crate::components::ui::dropdown_menu::{self as menu, Entry};
use crate::components::dashboard::settings::shell;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::components::ui::table::{self, Column};
use crate::globals::color;
use crate::utils::api::{self, Remote};
use crate::utils::date::format_pppp;

pub struct ShowInvitations {
    invitations: Remote<Vec<Invitation>>,
    on_change: OnDone,
}

impl ShowInvitations {
    /// `on_change`: avisa a páxina para refrescar tamén os usuarios (`utils.user.all.invalidate`).
    pub fn new(on_change: OnDone, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            invitations: Remote::Loading,
            on_change,
        };
        this.refetch(cx);
        this
    }

    pub fn refetch(&mut self, cx: &mut Context<Self>) {
        let request = api::call(cx, |c| async move { organization::all_invitations(&c).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.invitations = result.into();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn remove(&mut self, invitation_id: String, window: &mut Window, cx: &mut Context<Self>) {
        let request = api::call(cx, move |c| async move { organization::remove_invitation(&c, &invitation_id).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.refetch(cx);
                        sonner::success("Invitation removed", None, cx);
                    }
                    Err(err) => {
                        sonner::error(shell::error_message(&err), cx);
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn add_button(&self, id: &'static str, cx: &mut Context<Self>) -> Button {
        let weak = cx.entity().downgrade();
        let on_change = self.on_change.clone();
        add_invitation::button(
            id,
            Rc::new(move |window, cx| {
                weak.update(cx, |this, cx| this.refetch(cx)).ok();
                on_change(window, cx);
            }),
        )
    }
}

impl Render for ShowInvitations {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let origin = api::base_url(cx);
        let body = match &self.invitations {
            Remote::Loading => shell::loading(px(240.)).into_any_element(),
            Remote::Failed(err) => alert_block(AlertType::Error, err.clone()).into_any_element(),
            Remote::Ready(list) if list.is_empty() => shell::empty(Lucide::Users, "Invite users to your organization", px(240.))
                .child(self.add_button("add-invitation-empty", cx))
                .into_any_element(),
            Remote::Ready(list) => {
                let columns = [
                    Column::flex(2.),
                    Column::flex(1.),
                    Column::flex(1.),
                    Column::flex(2.),
                    Column::fixed(80.).right(),
                ];
                let center = |el: AnyElement| div().w_full().flex().justify_center().child(el).into_any_element();
                let header = table::column_header(
                    &columns,
                    vec![
                        "Email".into_any_element(),
                        center("Role".into_any_element()),
                        center("Status".into_any_element()),
                        center("Expires At".into_any_element()),
                        "Actions".into_any_element(),
                    ],
                );
                let weak = cx.entity().downgrade();
                let count = list.len();
                let rows = list.iter().enumerate().map(|(i, inv)| {
                    let expires = parse_date(&inv.expires_at);
                    let expired = expires.is_some_and(|d| d <= Utc::now());
                    let role = badge(
                        if inv.role == "owner" { BadgeVariant::Default } else { BadgeVariant::Secondary },
                        inv.role.clone(),
                    );
                    let status = badge(
                        match inv.status.as_str() {
                            "pending" => BadgeVariant::Secondary,
                            "canceled" => BadgeVariant::Destructive,
                            _ => BadgeVariant::Default,
                        },
                        inv.status.clone(),
                    );
                    let expires_cell = div()
                        .flex()
                        .gap_1()
                        .child(expires.map(format_pppp).unwrap_or_default())
                        .when(expired, |el| el.child(div().text_color(color::muted_foreground()).child("(Expired)")));
                    let trigger_id = SharedString::from(format!("invitation-actions-{}", inv.id));
                    let (id, pending) = (inv.id.clone(), inv.status == "pending");
                    let (link, weak) = (format!("{origin}/invitation?token={}", inv.id), weak.clone());
                    let actions = menu::dropdown(
                        trigger_id.clone(),
                        Button::new(trigger_id).variant(Variant::Ghost).size(Size::IconSm).size_8().child(icon(Lucide::Ellipsis)),
                        true,
                        None,
                        move |_, _, _| {
                            let mut entries = vec![Entry::Label("Actions".into())];
                            if !expired && pending {
                                let link = link.clone();
                                entries.push(Entry::item(None::<Div>, "Copy Invitation", move |_, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(link.clone()));
                                    sonner::success("Invitation Copied to clipboard", None, cx);
                                }));
                            }
                            let (id, weak) = (id.clone(), weak.clone());
                            entries.push(Entry::item(None::<Div>, "Remove Invitation", move |window, cx| {
                                let id = id.clone();
                                weak.update(cx, |this, cx| this.remove(id, window, cx)).ok();
                            }));
                            entries
                        },
                    );
                    table::column_row(
                        ("invitation-row", i),
                        &columns,
                        vec![
                            div().truncate().child(inv.email.clone()).into_any_element(),
                            center(role.into_any_element()),
                            center(status.into_any_element()),
                            center(expires_cell.into_any_element()),
                            actions.into_any_element(),
                        ],
                        i + 1 == count,
                    )
                });
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .min_h(px(240.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .w_full()
                            .child(header)
                            .children(rows)
                            // `TableCaption`
                            .child(
                                div()
                                    .mt_4()
                                    .text_sm()
                                    .text_center()
                                    .text_color(color::muted_foreground())
                                    .child("See all invitations"),
                            ),
                    )
                    .child(div().flex().w_full().justify_end().child(self.add_button("add-invitation", cx)))
                    .into_any_element()
            }
        };

        shell::settings_card(
            shell::max_w_5xl(),
            div()
                .flex()
                .flex_col()
                .child(shell::header(Lucide::Mail, "Invitations", "Create invitations to your organization."))
                .child(shell::content().child(body)),
        )
    }
}
