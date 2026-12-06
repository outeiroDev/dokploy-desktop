//! ≈ `components/proprietary/license-keys/license-key.tsx` (`LicenseKeySettings`): activar
//! as funcións enterprise e activar, validar ou desactivar a licenza.
//!
//! O texto do enlace segue v0.31.8 ("Contact us here."); canary enlaza "Contact us".

use dokploy_api::routers::proprietary::license_key;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::advanced::form::error_message;
use crate::components::dashboard::application::form;
use crate::components::dashboard::settings::servers::ui::{self, fetch};
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, sonner, switch};
use crate::globals::{color, radius};
use crate::utils::session;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Save,
    Activate,
    Validate,
    Deactivate,
}

pub struct LicenseKeySettings {
    /// `getEnterpriseSettings` (`None` mentres carga: `isPending`).
    enabled: Option<bool>,
    /// `haveValidLicenseKey` (`None` mentres carga: `isCheckingLicenseKey`).
    have_valid: Option<bool>,
    license_key: Entity<InputState>,
    /// Mutation en curso.
    running: Option<Action>,
    _subscriptions: Vec<Subscription>,
}

impl LicenseKeySettings {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let license_key = form::input_state("Enter your enterprise license key", window, cx);
        let subscriptions = vec![cx.subscribe(&license_key, |_, _, e: &InputEvent, cx| {
            if let InputEvent::Change = e {
                cx.notify();
            }
        })];
        let mut this = Self {
            enabled: None,
            have_valid: None,
            license_key,
            running: None,
            _subscriptions: subscriptions,
        };
        this.load_settings(window, cx);
        this.load_have_valid(cx);
        this
    }

    /// `utils.licenseKey.getEnterpriseSettings.invalidate()`; o `useEffect` copia a
    /// licenza gardada no campo se a hai.
    fn load_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let request = crate::utils::api::call(cx, |c| async move { license_key::get_enterprise_settings(&c).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                if let Ok(settings) = result {
                    this.enabled = Some(settings.enable_enterprise_features);
                    if !settings.license_key.is_empty() {
                        form::set_input(&this.license_key, settings.license_key, window, cx);
                    }
                } else {
                    this.enabled.get_or_insert(false);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `utils.licenseKey.haveValidLicenseKey.invalidate()`: tamén na sesión (o menú lateral
    /// depende del).
    fn load_have_valid(&mut self, cx: &mut Context<Self>) {
        fetch(cx, |c| async move { license_key::have_valid_license_key(&c).await }, |this: &mut Self, r, cx| {
            let valid = r.unwrap_or(false);
            this.have_valid = Some(valid);
            session::session(cx).update(cx, |s, cx| {
                s.have_valid_license = valid;
                cx.notify();
            });
        });
    }

    /// `updateEnterpriseSettings({ enableEnterpriseFeatures })`
    fn set_enabled(&mut self, next: bool, enabling: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.running.is_some() {
            return;
        }
        self.running = Some(Action::Save);
        let request = crate::utils::api::call(cx, move |c| async move {
            license_key::update_enterprise_settings(&c, next).await
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.running = None;
                match result {
                    Ok(()) => {
                        this.load_settings(window, cx);
                        sonner::success(
                            if enabling { "Enterprise features enabled" } else { "Enterprise features updated" },
                            None,
                            cx,
                        );
                    }
                    Err(_) => {
                        sonner::error(
                            if enabling {
                                "Failed to enable enterprise features"
                            } else {
                                "Failed to update enterprise features"
                            },
                            cx,
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn activate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.running.is_some() {
            return;
        }
        self.running = Some(Action::Activate);
        let key = self.license_key.read(cx).value().to_string();
        let request = crate::utils::api::call(cx, move |c| async move { license_key::activate(&c, &key).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.running = None;
                match result {
                    Ok(()) => {
                        this.load_settings(window, cx);
                        this.load_have_valid(cx);
                        sonner::success("License key activated", None, cx);
                    }
                    Err(err) => {
                        sonner::error(error_message(&err), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn validate(&mut self, cx: &mut Context<Self>) {
        if self.running.is_some() {
            return;
        }
        self.running = Some(Action::Validate);
        fetch(cx, |c| async move { license_key::validate(&c).await }, |this: &mut Self, r, cx| {
            this.running = None;
            match r {
                Ok(true) => {
                    sonner::success("License key is valid", None, cx);
                }
                Ok(false) => {
                    sonner::error("License key is invalid", cx);
                }
                Err(err) => {
                    sonner::error(error_message(&err), cx);
                }
            }
        });
        cx.notify();
    }

    fn deactivate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.running.is_some() {
            return;
        }
        self.running = Some(Action::Deactivate);
        let request = crate::utils::api::call(cx, |c| async move { license_key::deactivate(&c).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.running = None;
                match result {
                    Ok(()) => {
                        this.load_settings(window, cx);
                        this.load_have_valid(cx);
                        form::set_input(&this.license_key, "", window, cx);
                        sonner::success("License key deactivated", None, cx);
                    }
                    Err(err) => {
                        sonner::error(error_message(&err), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn header(&self, enabled: bool, cx: &mut Context<Self>) -> Div {
        let busy = self.enabled.is_none() || matches!(self.running, Some(Action::Save | Action::Deactivate));
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(icon(Lucide::Key).size_6().text_color(color::muted_foreground()))
                            .child(card::title_xl("License Key")),
                    )
                    .when(enabled, |el| {
                        el.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().text_xs().text_color(color::muted_foreground()).child("Enabled"))
                                .child(switch::switch(
                                    "enterprise-features",
                                    true,
                                    busy,
                                    cx.listener(|this, _, window, cx| this.set_enabled(false, false, window, cx)),
                                )),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .text_sm()
                    .text_color(color::muted_foreground())
                    .child("To unlock extra features you need an enterprise license key. Contact us\u{a0}")
                    .child(
                        div()
                            .id("license-contact")
                            .underline()
                            .cursor_pointer()
                            .on_click(|_, _, cx| cx.open_url("https://dokploy.com/contact"))
                            .child("here"),
                    )
                    .child("."),
            )
    }

    fn license_form(&self, cx: &mut Context<Self>) -> Div {
        let have_valid = self.have_valid == Some(true);
        let running = self.running;
        let key_empty = self.license_key.read(cx).value().trim().is_empty();
        div()
            .flex()
            .items_end()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .child(div().mb_2().text_sm().font_weight(FontWeight::MEDIUM).child("License Key"))
                    .child(form::text_input(&self.license_key)),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .when(have_valid, |el| {
                        let this = cx.entity().downgrade();
                        el.child(
                            Button::new("license-deactivate")
                                .variant(Variant::Destructive)
                                .disabled(running == Some(Action::Deactivate))
                                .loading(running == Some(Action::Deactivate))
                                .on_click(move |_, window, cx| {
                                    let this = this.clone();
                                    dialog_action::confirm(
                                        window,
                                        cx,
                                        "Deactivate License Key",
                                        "Are you sure you want to deactivate this license key? This will disable enterprise features.",
                                        move |window, cx| {
                                            this.update(cx, |this, cx| this.deactivate(window, cx)).ok();
                                        },
                                    );
                                })
                                .child("Deactivate"),
                        )
                        .child(
                            Button::new("license-validate")
                                .variant(Variant::Outline)
                                .disabled(matches!(running, Some(Action::Save | Action::Deactivate)))
                                .loading(running == Some(Action::Validate))
                                .on_click(cx.listener(|this, _, _, cx| this.validate(cx)))
                                .child("Validate"),
                        )
                    })
                    .when(!have_valid, |el| {
                        el.child(
                            Button::new("license-activate")
                                .variant(Variant::Secondary)
                                .disabled(
                                    matches!(running, Some(Action::Save | Action::Validate | Action::Deactivate))
                                        || key_empty,
                                )
                                .loading(running == Some(Action::Activate))
                                .on_click(cx.listener(|this, _, window, cx| this.activate(window, cx)))
                                .child("Activate"),
                        )
                    }),
            )
    }

    fn enable_prompt(&self, min_h: Pixels, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_4()
            .min_h(min_h)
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
                            .p_4()
                            .rounded_full()
                            .bg(color::muted())
                            .child(icon(Lucide::ShieldCheck).size_8().text_color(color::muted_foreground())),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Enterprise Features"))
                            .child(div().text_sm().text_color(color::muted_foreground()).child(
                                "Unlock advanced capabilities like SSO, Audit logs, whitelabeling and more.",
                            )),
                    ),
            )
            .child(
                Button::new("enable-enterprise")
                    .loading(self.running == Some(Action::Save))
                    .disabled(self.enabled.is_none() || self.running == Some(Action::Deactivate))
                    .on_click(cx.listener(|this, _, window, cx| this.set_enabled(true, true, window, cx)))
                    .child("Enable Enterprise Features"),
            )
    }
}

impl Render for LicenseKeySettings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size().height;
        let enabled = self.enabled == Some(true);
        let body = if self.have_valid.is_none() {
            div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .min_h(viewport * 0.25)
                .child(ui::spin("license-checking", icon(Lucide::LoaderCircle).size_6().text_color(color::muted_foreground())))
                .child(div().text_sm().text_color(color::muted_foreground()).child("Checking license key..."))
        } else {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(self.header(enabled, cx))
                .child(if enabled { self.license_form(cx) } else { self.enable_prompt(viewport * 0.3, cx) })
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .p_4()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .child(body)
    }
}
