//! ≈ `components/dashboard/settings/ssh-keys/show-ssh-keys.tsx` (en Dokploy o compoñente
//! chámase `ShowDestinations`): lista das chaves SSH con editar e borrar.

use std::rc::Rc;

use dokploy_api::routers::ssh_key;
use dokploy_api::schema::ssh_key::SshKey;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::handle_ssh_keys;
use crate::components::dashboard::settings::servers::OnChange;
use crate::components::dashboard::settings::servers::ui::{self, fetch};
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{self, Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::utils::date::format_distance_to_now;
use crate::utils::session;

pub struct ShowSshKeys {
    /// `None` mentres `sshKey.all` está pendente.
    keys: Option<Vec<SshKey>>,
    removing: bool,
    _session: Subscription,
}

impl ShowSshKeys {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            keys: None,
            removing: false,
            _session: cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
        };
        this.refetch(cx);
        this
    }

    fn refetch(&mut self, cx: &mut Context<Self>) {
        fetch(cx, |c| async move { ssh_key::all(&c).await }, |this: &mut Self, r, _| {
            this.keys = Some(r.unwrap_or_default());
        });
    }

    fn on_saved(cx: &mut Context<Self>) -> OnChange {
        let weak = cx.entity().downgrade();
        Rc::new(move |_, cx| {
            weak.update(cx, |this, cx| this.refetch(cx)).ok();
        })
    }

    fn remove(&mut self, ssh_key_id: String, cx: &mut Context<Self>) {
        self.removing = true;
        fetch(cx, move |c| async move { ssh_key::remove(&c, &ssh_key_id).await }, |this: &mut Self, r, cx| {
            this.removing = false;
            match r {
                Ok(()) => {
                    sonner::success("SSH Key deleted successfully", None, cx);
                    this.refetch(cx);
                }
                Err(_) => {
                    sonner::error("Error deleting SSH Key", cx);
                }
            }
        });
        cx.notify();
    }

    /// `<HandleSSHKeys />` sen `sshKeyId`: "Add SSH Key".
    fn add_button(cx: &mut Context<Self>) -> Button {
        let on_saved = Self::on_saved(cx);
        Button::new("add-ssh-key")
            .on_click(move |_, window, cx| handle_ssh_keys::open(None, on_saved.clone(), window, cx))
            .child(icon(Lucide::Plus))
            .child("Add SSH Key")
    }

    fn key_row(&self, index: usize, key: &SshKey, can_delete: bool, cx: &mut Context<Self>) -> Div {
        let on_saved = Self::on_saved(cx);
        let edit_id = key.ssh_key_id.clone();
        let delete_id = key.ssh_key_id.clone();
        let this = cx.entity().downgrade();
        div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .p_1()
            .rounded(radius::lg())
            .bg(color::sidebar())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .p(px(14.))
                    .rounded(radius::lg())
                    .bg(color::background())
                    .border_1()
                    .border_color(color::border())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(format!("{}. {}", index + 1, key.name)),
                            )
                            .when_some(key.description.clone().filter(|d| !d.is_empty()), |el, d| {
                                el.child(div().text_xs().text_color(color::muted_foreground()).child(d)).child(
                                    div().text_xs().text_color(color::muted_foreground()).child(format!(
                                        "Created: {}",
                                        key.created_at.map(format_distance_to_now).unwrap_or_default()
                                    )),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .child(
                                Button::new(("edit-ssh-key", index))
                                    .variant(Variant::Ghost)
                                    .size(Size::Icon)
                                    .on_click(move |_, window, cx| {
                                        handle_ssh_keys::open(Some(edit_id.clone()), on_saved.clone(), window, cx)
                                    })
                                    .child(icon(Lucide::SquarePen).size_3p5().text_color(color::primary())),
                            )
                            .when(can_delete, |el| {
                                el.child(
                                    Button::new(("delete-ssh-key", index))
                                        .variant(Variant::Ghost)
                                        .size(Size::Icon)
                                        .loading(self.removing)
                                        .on_click(move |_, window, cx| {
                                            let (this, id) = (this.clone(), delete_id.clone());
                                            dialog_action::confirm(
                                                window,
                                                cx,
                                                "Delete SSH Key",
                                                "Are you sure you want to delete this SSH Key?",
                                                move |_, cx| {
                                                    let id = id.clone();
                                                    this.update(cx, |this, cx| this.remove(id, cx)).ok();
                                                },
                                            );
                                        })
                                        .when(!self.removing, |b| b.child(icon::trash_2().text_color(color::primary()))),
                                )
                            }),
                    ),
            )
    }
}

impl Render for ShowSshKeys {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let permissions = session::session(cx).read(cx).permissions.clone();
        let can_create = permissions.can("sshKeys", "create");
        let can_delete = permissions.can("sshKeys", "delete");
        let min_h = window.viewport_size().height * 0.25;

        let content = match self.keys.clone() {
            None => div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .min_h(min_h)
                .text_sm()
                .text_color(color::muted_foreground())
                .child("Loading...")
                .child(ui::spinner("ssh-keys-loading")),
            Some(keys) if keys.is_empty() => div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .min_h(min_h)
                .child(icon(Lucide::KeyRound).size_8().text_color(color::muted_foreground()))
                .child(
                    div()
                        .text_base()
                        .text_center()
                        .text_color(color::muted_foreground())
                        .child("You don't have any SSH keys"),
                )
                .when(can_create, |el| el.child(Self::add_button(cx))),
            Some(keys) => div()
                .flex()
                .flex_col()
                .gap_4()
                .min_h(min_h)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .children(keys.iter().enumerate().map(|(i, k)| self.key_row(i, k, can_delete, cx))),
                )
                .when(can_create, |el| {
                    el.child(div().flex().flex_wrap().gap_2().w_full().justify_end().child(Self::add_button(cx)))
                }),
        };

        div().w_full().child(
            card::card()
                .h_full()
                .bg(color::sidebar())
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
                                        .child(icon(Lucide::KeyRound).size_6().text_color(color::muted_foreground()))
                                        .child("SSH Keys"),
                                )
                                .child(card::description(
                                    "Create and manage SSH Keys, you can use them to access your servers, git private repositories, and more.",
                                )),
                        )
                        .child(div().px_6().py_8().border_t_1().border_color(color::border()).child(content)),
                ),
        )
    }
}
