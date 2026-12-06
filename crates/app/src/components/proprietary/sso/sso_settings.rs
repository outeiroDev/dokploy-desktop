//! ≈ `components/proprietary/sso/sso-settings.tsx` (`SSOSettings`): provedores OIDC/SAML
//! rexistrados (detalles, editar, borrar), "Manage origins" e "Manage SCIM".
//!
//! Rexistrar e editar provedores abren a web (ver `register_oidc_dialog`).

use dokploy_api::routers::proprietary::sso::{self, SsoProvider};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::Value;

use super::register_oidc_dialog::register_oidc_dialog;
use super::register_saml_dialog::register_saml_dialog;
use super::scim_dialog;
use crate::components::dashboard::application::form;
use crate::components::dashboard::settings::servers::ui::{self, fetch};
use crate::components::shared::dialog_action;
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{self, Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};

/// `parseOidcConfig` (detalles): `clientId` e `scopes`.
pub fn parse_oidc_config(config: &str) -> Option<(Option<String>, Vec<String>)> {
    let v: Value = serde_json::from_str(config).ok()?;
    let client_id = v.get("clientId").and_then(Value::as_str).map(str::to_string);
    let scopes = v
        .get("scopes")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    Some((client_id, scopes))
}

/// `parseSamlConfig` (detalles): `entryPoint`.
pub fn parse_saml_config(config: &str) -> Option<String> {
    let v: Value = serde_json::from_str(config).ok()?;
    v.get("entryPoint").and_then(Value::as_str).map(str::to_string)
}

/// "Callback URL (configure in your IdP)"
pub fn callback_url(base_url: &str, provider_id: &str, saml: bool) -> String {
    let base = if base_url.is_empty() { "{baseURL}" } else { base_url };
    let path = if saml { "/api/auth/sso/saml2/callback/" } else { "/api/auth/sso/callback/" };
    format!("{base}{path}{provider_id}")
}

fn has(config: &Option<String>) -> bool {
    config.as_deref().is_some_and(|c| !c.is_empty())
}

pub struct SsoSettings {
    /// `sso.listProviders` (`None` = `isPending`).
    providers: Option<Vec<SsoProvider>>,
    is_deleting: bool,
}

impl SsoSettings {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            providers: None,
            is_deleting: false,
        };
        this.refetch(cx);
        this
    }

    fn refetch(&mut self, cx: &mut Context<Self>) {
        fetch(cx, |c| async move { sso::list_providers(&c).await }, |this: &mut Self, r, _| {
            this.providers = Some(r.unwrap_or_default());
        });
    }

    fn delete(&mut self, provider_id: String, cx: &mut Context<Self>) {
        self.is_deleting = true;
        fetch(cx, move |c| async move { sso::delete_provider(&c, &provider_id).await }, |this: &mut Self, r, cx| {
            this.is_deleting = false;
            match r {
                Ok(()) => {
                    sonner::success("Provider removed", None, cx);
                    this.refetch(cx);
                }
                Err(err) => {
                    sonner::error(ui::message(&err), cx);
                }
            }
        });
        cx.notify();
    }

    fn provider_card(&self, index: usize, provider: &SsoProvider, cx: &mut Context<Self>) -> Div {
        let is_oidc = has(&provider.oidc_config);
        let is_saml = has(&provider.saml_config);
        let details = provider.clone();
        let this = cx.entity().downgrade();
        let id = provider.provider_id.clone();
        let edit = |id: &'static str| {
            Button::new((id, index))
                .variant(Variant::Ghost)
                .size(Size::Sm)
                .child(icon(Lucide::Pencil).size_3())
                .child("Edit")
        };
        card::card()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .bg(color::background())
            .child(
                card::card_header().pb_2().child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_base().font_weight(FontWeight::MEDIUM).child(provider.provider_id.clone()))
                        .child(div().text_xs().text_color(color::muted_foreground()).child(provider.issuer.clone()))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_1()
                                .mt_1()
                                .child(badge(BadgeVariant::Secondary, provider.domain.clone()))
                                .when(is_oidc, |el| el.child(badge(BadgeVariant::Outline, "OIDC")))
                                .when(is_saml, |el| el.child(badge(BadgeVariant::Outline, "SAML"))),
                        ),
                ),
            )
            .child(
                card::card_content()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        Button::new(("sso-details", index))
                            .variant(Variant::Ghost)
                            .size(Size::Sm)
                            .on_click(move |_, window, cx| open_details(details.clone(), window, cx))
                            .child(icon(Lucide::Eye).size_3())
                            .child("View details"),
                    )
                    .when(is_oidc, |el| el.child(register_oidc_dialog(edit("sso-edit-oidc"))))
                    .when(is_saml, |el| el.child(register_saml_dialog(edit("sso-edit-saml"))))
                    .child(
                        Button::new(("sso-remove", index))
                            .variant(Variant::Ghost)
                            .size(Size::Sm)
                            .text_color(color::destructive())
                            .disabled(self.is_deleting)
                            .on_click(move |_, window, cx| {
                                let (this, id) = (this.clone(), id.clone());
                                dialog_action::confirm_destructive(
                                    window,
                                    cx,
                                    "Remove SSO provider",
                                    format!(
                                        "Remove provider \"{id}\"? Users will no longer be able to sign in with this IdP."
                                    ),
                                    move |_, cx| {
                                        let id = id.clone();
                                        this.update(cx, |this, cx| this.delete(id, cx)).ok();
                                    },
                                );
                            })
                            .child(icon::trash_2().size_3().text_color(color::destructive()))
                            .child("Remove"),
                    ),
            )
    }
}

fn add_buttons(id: &'static str, primary: Variant, second: Variant, size: Size) -> Div {
    div()
        .flex()
        .flex_wrap()
        .gap_2()
        .child(register_oidc_dialog(
            Button::new((id, 0usize))
                .variant(primary)
                .size(size)
                .child(icon(Lucide::LogIn))
                .child("Add OIDC provider"),
        ))
        .child(register_saml_dialog(
            Button::new((id, 1usize))
                .variant(second)
                .size(size)
                .child(icon(Lucide::LogIn))
                .child("Add SAML provider"),
        ))
}

impl Render for SsoSettings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vh = window.viewport_size().height;
        let body = match self.providers.clone() {
            None => div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .min_h(vh * 0.25)
                .child(ui::spin("sso-loading", icon(Lucide::LoaderCircle).size_6().text_color(color::muted_foreground())))
                .child(div().text_sm().text_color(color::muted_foreground()).child("Loading providers...")),
            Some(providers) if !providers.is_empty() => {
                let rows = providers.chunks(2).enumerate().map(|(r, pair)| {
                    div()
                        .flex()
                        .gap_3()
                        .children(pair.iter().enumerate().map(|(c, p)| self.provider_card(r * 2 + c, p, cx)))
                        .when(pair.len() == 1, |el| el.child(div().flex_1()))
                });
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(add_buttons("sso-add-top", Variant::Secondary, Variant::Secondary, Size::Sm))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child("Registered providers"))
                            .children(rows),
                    )
            }
            Some(_) => div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_4()
                .min_h(vh * 0.3)
                .text_center()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_2()
                        .max_w(px(400.))
                        .child(
                            div()
                                .rounded_full()
                                .bg(color::muted())
                                .p_4()
                                .child(icon(Lucide::LogIn).size_8().text_color(color::muted_foreground())),
                        )
                        .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("No SSO providers"))
                        .child(div().text_sm().text_color(color::muted_foreground()).child(
                            "Add an OIDC or SAML provider so users can sign in with their organization's IdP (e.g. Okta, Azure AD).",
                        )),
                )
                .child(add_buttons("sso-add-empty", Variant::Secondary, Variant::Outline, Size::Default).justify_center()),
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .p_4()
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(icon(Lucide::LogIn).size_6().text_color(color::muted_foreground()))
                                    .child(card::title_xl("Single Sign-On (SSO)")),
                            )
                            .child(card::description(
                                "Configure OIDC or SAML identity providers for enterprise sign-in. Users can sign in with their organization's IdP.",
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .flex_shrink_0()
                            .gap_2()
                            .child(
                                Button::new("sso-manage-origins")
                                    .variant(Variant::Outline)
                                    .size(Size::Sm)
                                    .on_click(|_, window, cx| open_trusted_origins(window, cx))
                                    .child(icon(Lucide::Shield))
                                    .child("Manage origins"),
                            )
                            .child(
                                Button::new("sso-manage-scim")
                                    .variant(Variant::Outline)
                                    .size(Size::Sm)
                                    .on_click(|_, window, cx| scim_dialog::open(window, cx))
                                    .child(icon(Lucide::KeyRound))
                                    .child("Manage SCIM"),
                            ),
                    ),
            )
            .child(body)
    }
}

// --- "SSO provider details" ---

fn detail(label: &'static str, value: impl Into<SharedString>, mono: bool) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(color::muted_foreground()).child(label))
        .child(
            div()
                .rounded(radius::md())
                .bg(color::muted())
                .px_2()
                .py_1p5()
                .text_sm()
                .when(mono, |el| el.font_family("monospace"))
                .child(value.into()),
        )
}

fn open_details(provider: SsoProvider, window: &mut Window, cx: &mut App) {
    let base_url = super::base_url(cx);
    window.open_dialog(cx, move |dialog, _, _| {
        let oidc = provider.oidc_config.as_deref().filter(|c| !c.is_empty()).and_then(parse_oidc_config);
        let entry_point = provider.saml_config.as_deref().filter(|c| !c.is_empty()).and_then(parse_saml_config);
        let saml = has(&provider.saml_config);
        dialog
            .w(px(480.))
            .title(ui::dialog_header(
                "SSO provider details",
                Some("Use Edit to change provider settings (OIDC or SAML)."),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .py_2()
                    .child(detail("Provider ID", provider.provider_id.clone(), true))
                    .child(detail("Issuer URL", provider.issuer.clone(), false))
                    .child(detail("Domain", provider.domain.clone(), false))
                    .when_some(oidc, |el, (client_id, scopes)| {
                        el.when_some(client_id, |el, id| el.child(detail("Client ID", id, true)))
                            .when(!scopes.is_empty(), |el| el.child(detail("Scopes", scopes.join(" "), false)))
                    })
                    .when_some(entry_point, |el, ep| el.child(detail("Entry point", ep, false)))
                    .child(
                        detail(
                            "Callback URL (configure in your IdP)",
                            callback_url(&base_url, &provider.provider_id, saml),
                            true,
                        )
                        .text_xs(),
                    )
                    .child(
                        div().flex().justify_end().child(
                            Button::new("sso-details-close")
                                .variant(Variant::Outline)
                                .on_click(|_, window, cx| window.close_dialog(cx))
                                .child("Close"),
                        ),
                    ),
            )
    });
}

// --- "Trusted origins" ---

fn open_trusted_origins(window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| TrustedOrigins::new(window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(480.))
            .title(ui::dialog_header(
                div().flex().items_center().gap_2().child(icon(Lucide::Shield).size_5()).child("Trusted origins"),
                Some("Manage allowed origins for SSO callbacks. Add, edit, or remove origins for your account."),
            ))
            .child(view.clone())
    });
}

struct TrustedOrigins {
    /// `sso.getTrustedOrigins` (`= []` mentres carga).
    origins: Vec<String>,
    editing: Option<String>,
    editing_value: Entity<InputState>,
    new_origin: Entity<InputState>,
    is_adding: bool,
    is_removing: bool,
    is_updating: bool,
    _subs: Vec<Subscription>,
}

impl TrustedOrigins {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editing_value = form::input_state("https://...", window, cx);
        let new_origin = form::input_state("https://example.com", window, cx);
        let subs = vec![
            cx.observe(&editing_value, |_, _, cx| cx.notify()),
            cx.observe(&new_origin, |_, _, cx| cx.notify()),
            // `onKeyDown Enter` → `handleAddOrigin`
            cx.subscribe_in(&new_origin, window, |this, _, e: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = e {
                    this.add(window, cx);
                }
            }),
        ];
        let mut this = Self {
            origins: Vec::new(),
            editing: None,
            editing_value,
            new_origin,
            is_adding: false,
            is_removing: false,
            is_updating: false,
            _subs: subs,
        };
        this.refetch(cx);
        this
    }

    fn refetch(&mut self, cx: &mut Context<Self>) {
        fetch(cx, |c| async move { sso::get_trusted_origins(&c).await }, |this: &mut Self, r, _| {
            this.origins = r.unwrap_or_default();
        });
    }

    /// `handleAddOrigin`
    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = self.new_origin.read(cx).value().trim().to_string();
        if value.is_empty() || self.is_adding {
            return;
        }
        self.is_adding = true;
        let request = crate::utils::api::call(cx, move |c| async move { sso::add_trusted_origin(&c, &value).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.is_adding = false;
                match result {
                    Ok(()) => {
                        sonner::success("Trusted origin added", None, cx);
                        form::set_input(&this.new_origin, "", window, cx);
                        this.refetch(cx);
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

    /// `handleRemoveOrigin`
    fn remove(&mut self, origin: String, cx: &mut Context<Self>) {
        self.is_removing = true;
        let target = origin.clone();
        fetch(cx, move |c| async move { sso::remove_trusted_origin(&c, &target).await }, move |this: &mut Self, r, cx| {
            this.is_removing = false;
            match r {
                Ok(()) => {
                    sonner::success("Trusted origin removed", None, cx);
                    if this.editing.as_deref() == Some(origin.as_str()) {
                        this.editing = None;
                    }
                    this.refetch(cx);
                }
                Err(err) => {
                    sonner::error(ui::message(&err), cx);
                }
            }
        });
        cx.notify();
    }

    /// `handleStartEdit`
    fn start_edit(&mut self, origin: String, window: &mut Window, cx: &mut Context<Self>) {
        form::set_input(&self.editing_value, origin.clone(), window, cx);
        self.editing = Some(origin);
        // `autoFocus`
        let input = self.editing_value.clone();
        window.defer(cx, move |window, cx| input.update(cx, |s, cx| s.focus(window, cx)));
        cx.notify();
    }

    /// `handleSaveEdit`
    fn save_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = self.editing_value.read(cx).value().trim().to_string();
        let Some(old) = self.editing.clone().filter(|_| !value.is_empty()) else {
            self.editing = None;
            cx.notify();
            return;
        };
        self.is_updating = true;
        let request =
            crate::utils::api::call(cx, move |c| async move { sso::update_trusted_origin(&c, &old, &value).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.is_updating = false;
                match result {
                    Ok(()) => {
                        sonner::success("Trusted origin updated", None, cx);
                        this.editing = None;
                        form::set_input(&this.editing_value, "", window, cx);
                        this.refetch(cx);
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

    fn origin_row(&self, index: usize, origin: &str, cx: &mut Context<Self>) -> Div {
        let row = div()
            .flex()
            .items_center()
            .gap_2()
            .rounded(radius::md())
            .border_1()
            .border_color(color::border())
            .bg(color::alpha(color::muted(), 0.3))
            .px_3()
            .py_2();
        if self.editing.as_deref() == Some(origin) {
            let can_save = !self.editing_value.read(cx).value().trim().is_empty() && !self.is_updating;
            return row
                .child(div().flex_1().child(form::text_input(&self.editing_value).font_family("monospace")))
                .child(
                    Button::new("save-origin")
                        .size(Size::Sm)
                        .disabled(!can_save)
                        .on_click(cx.listener(|this, _, window, cx| this.save_edit(window, cx)))
                        .child("Save"),
                )
                .child(
                    Button::new("cancel-origin")
                        .variant(Variant::Ghost)
                        .size(Size::Sm)
                        .on_click(cx.listener(|this, _, window, cx| {
                            // `handleCancelEdit`
                            this.editing = None;
                            form::set_input(&this.editing_value, "", window, cx);
                            cx.notify();
                        }))
                        .child("Cancel"),
                );
        }
        let (edit, remove) = (origin.to_string(), origin.to_string());
        let this = cx.entity().downgrade();
        row.child(div().flex_1().min_w_0().font_family("monospace").text_sm().child(origin.to_string()))
            .child(
                Button::new(("edit-origin", index))
                    .variant(Variant::Ghost)
                    .size(Size::IconSm)
                    .on_click(cx.listener(move |this, _, window, cx| this.start_edit(edit.clone(), window, cx)))
                    .child(icon(Lucide::Pencil).size_3p5()),
            )
            .child(
                Button::new(("remove-origin", index))
                    .variant(Variant::Ghost)
                    .size(Size::IconSm)
                    .disabled(self.is_removing)
                    .on_click(move |_, window, cx| {
                        let (this, origin) = (this.clone(), remove.clone());
                        dialog_action::confirm_destructive(
                            window,
                            cx,
                            "Remove trusted origin",
                            format!("Remove \"{origin}\" from trusted origins?"),
                            move |_, cx| {
                                let origin = origin.clone();
                                this.update(cx, |this, cx| this.remove(origin, cx)).ok();
                            },
                        );
                    })
                    .child(icon::trash_2().size_3p5().text_color(color::destructive())),
            )
    }
}

impl Render for TrustedOrigins {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let can_add = !self.new_origin.read(cx).value().trim().is_empty() && !self.is_adding;
        let origins = self.origins.clone();
        let list = if origins.is_empty() {
            div()
                .rounded(radius::md())
                .border_1()
                .border_dashed()
                .border_color(color::border())
                .bg(color::alpha(color::muted(), 0.3))
                .px_3()
                .py_4()
                .text_center()
                .text_sm()
                .text_color(color::muted_foreground())
                .child("No trusted origins yet. Add one below.")
        } else {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .children(origins.iter().enumerate().map(|(i, o)| self.origin_row(i, o, cx)))
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .py_2()
            .child(div().flex().flex_col().gap_2().child(form::label("Current origins")).child(list))
            .child(
                div().flex().flex_col().gap_2().child(form::label("Add trusted origin")).child(
                    div()
                        .flex()
                        .gap_2()
                        .child(div().flex_1().child(form::text_input(&self.new_origin).font_family("monospace")))
                        .child(
                            Button::new("add-origin")
                                .size(Size::Sm)
                                .disabled(!can_add)
                                .on_click(cx.listener(|this, _, window, cx| this.add(window, cx)))
                                .child(icon(Lucide::Plus))
                                .child("Add"),
                        ),
                ),
            )
            .child(
                div().flex().justify_end().child(
                    Button::new("close-origins")
                        .variant(Variant::Outline)
                        .on_click(|_, window, cx| window.close_dialog(cx))
                        .child("Close"),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{callback_url, parse_oidc_config, parse_saml_config};

    #[test]
    fn parses_configs() {
        let (id, scopes) = parse_oidc_config(r#"{"clientId":"abc","scopes":["openid","email"]}"#).unwrap();
        assert_eq!(id.as_deref(), Some("abc"));
        assert_eq!(scopes.join(" "), "openid email");
        assert!(parse_oidc_config("nope").is_none());
        assert_eq!(parse_saml_config(r#"{"entryPoint":"https://idp/sso"}"#).as_deref(), Some("https://idp/sso"));
    }

    #[test]
    fn callback_urls() {
        assert_eq!(callback_url("https://d.io", "okta", false), "https://d.io/api/auth/sso/callback/okta");
        assert_eq!(callback_url("", "az", true), "{baseURL}/api/auth/sso/saml2/callback/az");
    }
}
