//! ≈ `components/dashboard/settings/vault/show-vault-providers.tsx`: lista dos provedores de
//! segredos con editar e borrar.

use std::rc::Rc;

use dokploy_api::routers::vault_provider;
use dokploy_api::schema::vault_provider::VaultProvider;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::handle_vault_provider;
use crate::components::dashboard::settings::servers::OnChange;
use crate::components::dashboard::settings::servers::ui::{self, fetch};
use crate::components::icons::vault_provider_icons::vault_provider_icon;
use crate::components::shared::dialog_action;
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{self, Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::utils::session;

/// `providerLabels` da lista.
fn provider_label(provider_type: &str) -> String {
    match provider_type {
        "hashicorp" => "HashiCorp Vault",
        "infisical" => "Infisical",
        "aws" => "AWS Secrets Manager",
        "aws-parameter-store" => "AWS Parameter Store",
        "doppler" => "Doppler",
        "azure" => "Azure Key Vault",
        "scaleway" => "Scaleway Secret Manager",
        "phase" => "Phase",
        other => other,
    }
    .to_string()
}

pub struct ShowVaultProviders {
    /// `None` mentres `vaultProvider.all` está pendente.
    providers: Option<Vec<VaultProvider>>,
    removing: bool,
    _session: Subscription,
}

impl ShowVaultProviders {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            providers: None,
            removing: false,
            _session: cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
        };
        this.refetch(cx);
        this
    }

    fn refetch(&mut self, cx: &mut Context<Self>) {
        fetch(cx, |c| async move { vault_provider::all(&c).await }, |this: &mut Self, r, _| {
            this.providers = Some(r.unwrap_or_default());
        });
    }

    fn on_saved(cx: &mut Context<Self>) -> OnChange {
        let weak = cx.entity().downgrade();
        Rc::new(move |_, cx| {
            weak.update(cx, |this, cx| this.refetch(cx)).ok();
        })
    }

    fn remove(&mut self, vault_provider_id: String, cx: &mut Context<Self>) {
        self.removing = true;
        fetch(
            cx,
            move |c| async move { vault_provider::remove(&c, &vault_provider_id).await },
            |this: &mut Self, r, cx| {
                this.removing = false;
                match r {
                    Ok(()) => {
                        sonner::success("Secrets provider deleted", None, cx);
                        this.refetch(cx);
                    }
                    Err(_) => {
                        sonner::error("Error deleting the secrets provider", cx);
                    }
                }
            },
        );
        cx.notify();
    }

    /// `<HandleVaultProvider />` sen `vaultProviderId`: "Add Provider".
    fn add_button(cx: &mut Context<Self>) -> Button {
        let on_saved = Self::on_saved(cx);
        Button::new("add-vault-provider")
            .on_click(move |_, window, cx| handle_vault_provider::open(None, on_saved.clone(), window, cx))
            .child(icon(Lucide::Plus))
            .child("Add Provider")
    }

    fn row(&self, index: usize, provider: &VaultProvider, can_update: bool, can_delete: bool, cx: &mut Context<Self>) -> Div {
        let on_saved = Self::on_saved(cx);
        let edit_id = provider.vault_provider_id.clone();
        let delete_id = provider.vault_provider_id.clone();
        let this = cx.entity().downgrade();
        let assigned = provider.assignments.len();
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
                            .items_center()
                            .gap_3()
                            .child(vault_provider_icon(&provider.provider_type, px(28.)))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(provider.name.clone()))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(if assigned == 0 {
                                                badge(BadgeVariant::Destructive, "Not assigned")
                                            } else {
                                                badge(
                                                    BadgeVariant::Secondary,
                                                    format!(
                                                        "{assigned} {}",
                                                        if assigned == 1 { "project" } else { "projects" }
                                                    ),
                                                )
                                            })
                                            .child(badge(BadgeVariant::Outline, provider_label(&provider.provider_type)))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(color::muted_foreground())
                                                    .child(format!("${{{{vault.{}.…}}}}", provider.name)),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .when(can_update, |el| {
                                el.child(
                                    Button::new(("edit-vault-provider", index))
                                        .variant(Variant::Ghost)
                                        .size(Size::Icon)
                                        .on_click(move |_, window, cx| {
                                            handle_vault_provider::open(Some(edit_id.clone()), on_saved.clone(), window, cx)
                                        })
                                        .child(icon(Lucide::SquarePen).text_color(color::primary())),
                                )
                            })
                            .when(can_delete, |el| {
                                el.child(
                                    Button::new(("delete-vault-provider", index))
                                        .variant(Variant::Ghost)
                                        .size(Size::Icon)
                                        .loading(self.removing)
                                        .on_click(move |_, window, cx| {
                                            let (this, id) = (this.clone(), delete_id.clone());
                                            dialog_action::confirm_destructive(
                                                window,
                                                cx,
                                                "Delete Secrets Provider",
                                                "Deployments referencing this provider will fail. Are you sure?",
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

impl Render for ShowVaultProviders {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let permissions = session::session(cx).read(cx).permissions.clone();
        let can_create = permissions.can("vaultProvider", "create");
        let can_update = permissions.can("vaultProvider", "update");
        let can_delete = permissions.can("vaultProvider", "delete");
        let min_h = window.viewport_size().height * 0.25;

        let content = match self.providers.clone() {
            None => div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .min_h(min_h)
                .text_sm()
                .text_color(color::muted_foreground())
                .child("Loading...")
                .child(ui::spinner("vault-providers-loading")),
            Some(providers) if providers.is_empty() => div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .min_h(min_h)
                .child(icon(Lucide::Vault).size_8().text_color(color::muted_foreground()))
                .child(
                    div()
                        .text_base()
                        .text_center()
                        .text_color(color::muted_foreground())
                        .child("You don't have any secrets providers configured"),
                )
                .when(can_create, |el| el.child(Self::add_button(cx))),
            Some(providers) => div()
                .flex()
                .flex_col()
                .gap_4()
                .min_h(min_h)
                .child(div().flex().flex_col().gap_4().children(
                    providers.iter().enumerate().map(|(i, p)| self.row(i, p, can_update, can_delete, cx)),
                ))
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
                                .child(card::icon_title(Lucide::Vault, "Secrets Providers"))
                                .child(card::description(
                                    "Connect external secret managers and reference their secrets in environment variables with ${{vault.<name>.<secret>}}",
                                )),
                        )
                        .child(div().px_6().py_8().border_t_1().border_color(color::border()).child(content)),
                ),
        )
    }
}
