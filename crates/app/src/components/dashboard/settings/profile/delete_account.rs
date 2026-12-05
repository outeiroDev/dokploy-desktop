//! ≈ `components/dashboard/settings/profile/delete-account.tsx` (`DeleteAccount`): só en
//! Dokploy Cloud e para o owner. Pide un código por email e borra a conta.
//!
//! Despois de borrar, Dokploy fai `authClient.signOut()`; aquí a API key xa deixa de valer,
//! así que só se avisa.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use dokploy_api::routers::user;

use crate::components::dashboard::settings::shell;
use crate::components::dashboard::shared::form;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::trash_2;
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::utils::{api, session};

/// A tarxeta (`Card className="bg-transparent border-destructive/40"`).
pub struct DeleteAccount {
    /// `api.user.hasPassword` (`undefined` mentres carga: non se pinta).
    has_password: Option<bool>,
}

impl DeleteAccount {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let request = api::call(cx, |c| async move { user::has_password(&c).await });
        cx.spawn(async move |this, cx| {
            if let Ok(has) = request.await {
                this.update(cx, |this, cx| {
                    this.has_password = Some(has);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
        Self { has_password: None }
    }
}

impl Render for DeleteAccount {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = session::session(cx).read(cx);
        let email = s.auth.as_ref().map(|a| a.user.email.clone()).unwrap_or_default();
        let visible = s.is_cloud && s.auth.as_ref().is_some_and(|a| a.role == "owner") && self.has_password.is_some();
        if !visible {
            return div().into_any_element();
        }
        let has_password = self.has_password.unwrap_or(false);
        let bullet = |text: SharedString| {
            div()
                .flex()
                .gap_2()
                .child(div().child("•"))
                .child(div().flex_1().child(text))
        };
        let open_email = email.clone();
        card::card()
            .bg(transparent_black())
            .border_color(color::alpha(color::destructive(), 0.4))
            .child(
                card::card_header()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xl()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(color::destructive())
                            .child(trash_2().size_5())
                            .child("Delete account"),
                    )
                    .child(card::description(
                        "Permanently remove your account and all the data associated with it.",
                    )),
            )
            .child(
                card::card_content()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .pl_1()
                            .text_sm()
                            .text_color(color::muted_foreground())
                            .child(bullet("Active subscriptions are cancelled immediately. Invoices already issued are kept for accounting.".into()))
                            .child(bullet("Every organization you own is deleted, including its projects, services, environments, domains and server connections.".into()))
                            .child(bullet("In organizations you belong to but do not own, only your membership, API keys and the Git providers you connected are removed. Applications using those providers keep running but must be reconnected to redeploy.".into()))
                            .child(bullet("Containers already running on your servers are not touched.".into()))
                            .child(bullet(format!("We will email a confirmation code to {email} before anything is deleted.").into()))
                            .child(bullet("This action cannot be undone.".into())),
                    )
                    .child(
                        div().child(
                            Button::new("delete-account")
                                .variant(Variant::Destructive)
                                .on_click(move |_, window, cx| open(open_email.clone(), has_password, window, cx))
                                .child("Delete account"),
                        ),
                    ),
            )
            .into_any_element()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Request,
    Confirm,
}

/// O `AlertDialog` en dous pasos: pedir o código e confirmar.
struct DeleteAccountDialog {
    email: String,
    has_password: bool,
    step: Step,
    expires_in_minutes: u32,
    password: Entity<InputState>,
    code: Entity<InputState>,
    busy: bool,
    _subscriptions: Vec<Subscription>,
}

fn open(email: String, has_password: bool, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| {
        let password = cx.new(|cx| InputState::new(window, cx).masked(true).placeholder("Enter your password"));
        let code = cx.new(|cx| InputState::new(window, cx).placeholder("123456"));
        let sub = cx.subscribe_in(&code, window, |_, input, e: &InputEvent, window, cx| {
            // `e.target.value.replace(/\D/g, "")` con `maxLength={6}`.
            if matches!(e, InputEvent::Change) {
                let raw = input.read(cx).value().to_string();
                let digits: String = raw.chars().filter(char::is_ascii_digit).take(6).collect();
                if digits != raw {
                    input.update(cx, |s, cx| s.set_value(digits, window, cx));
                }
                cx.notify();
            }
        });
        let password_sub = cx.subscribe(&password, |_, _, _: &InputEvent, cx| cx.notify());
        DeleteAccountDialog {
            email,
            has_password,
            step: Step::Request,
            expires_in_minutes: 10,
            password,
            code,
            busy: false,
            _subscriptions: vec![sub, password_sub],
        }
    });
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(512.))
            .title(div().text_lg().font_weight(FontWeight::MEDIUM).child("Delete your account?"))
            .child(view.clone())
    });
}

impl DeleteAccountDialog {
    fn request_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let password = self.has_password.then(|| form::value(&self.password, cx));
        self.busy = true;
        cx.notify();
        let request = api::call(cx, move |c| async move {
            user::request_account_deletion_code(&c, password.as_deref()).await
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.busy = false;
                match result {
                    Ok(minutes) => {
                        this.expires_in_minutes = minutes;
                        this.code.update(cx, |s, cx| s.set_value("", window, cx));
                        this.step = Step::Confirm;
                        sonner::success(format!("We sent a confirmation code to {}", this.email), None, cx);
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

    fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let code = form::value(&self.code, cx);
        self.busy = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { user::delete_account(&c, &code).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.busy = false;
                match result {
                    Ok(()) => {
                        sonner::success("Your account has been deleted", None, cx);
                        window.close_dialog(cx);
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
}

impl Render for DeleteAccountDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let description = match self.step {
            Step::Request => format!(
                "This will permanently delete your account and every organization you own. We will send a confirmation code to {}.",
                self.email
            ),
            Step::Confirm => format!(
                "Enter the {}-minute code we sent to {} to confirm the deletion.",
                self.expires_in_minutes, self.email
            ),
        };
        let password_empty = form::value(&self.password, cx).is_empty();
        let code_len = form::value(&self.code, cx).len();
        let fields = match self.step {
            Step::Request if self.has_password => div()
                .flex()
                .flex_col()
                .gap_2()
                .child(form::label("Password"))
                .child(form::input(&self.password)),
            Step::Request => div(),
            Step::Confirm => div()
                .flex()
                .flex_col()
                .gap_2()
                .child(form::label("Confirmation code"))
                .child(form::input(&self.code))
                .child(
                    div()
                        .id("resend-code")
                        .text_sm()
                        .text_color(color::primary())
                        .when(!self.busy, |el| {
                            el.cursor_pointer()
                                .hover(|s| s.underline())
                                .on_click(cx.listener(|this, _, window, cx| this.request_code(window, cx)))
                        })
                        .when(self.busy, |el| el.opacity(0.5))
                        .child("Resend code"),
                ),
        };
        let action = match self.step {
            Step::Request => Button::new("send-code")
                .variant(Variant::Destructive)
                .disabled(self.busy || (self.has_password && password_empty))
                .loading(self.busy)
                .on_click(cx.listener(|this, _, window, cx| this.request_code(window, cx)))
                .child("Send confirmation code"),
            Step::Confirm => Button::new("confirm-delete")
                .variant(Variant::Destructive)
                .disabled(self.busy || code_len != 6)
                .loading(self.busy)
                .on_click(cx.listener(|this, _, window, cx| this.delete(window, cx)))
                .child("Delete account"),
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(div().text_sm().text_color(color::muted_foreground()).child(description))
            .child(fields)
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .pt_2()
                    .rounded(radius::lg())
                    .child(
                        Button::new("cancel-delete")
                            .variant(Variant::Outline)
                            .disabled(self.busy)
                            .on_click(|_, window, cx| window.close_dialog(cx))
                            .child("Cancel"),
                    )
                    .child(action),
            )
    }
}
