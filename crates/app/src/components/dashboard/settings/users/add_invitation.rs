//! ≈ `components/dashboard/settings/users/add-invitation.tsx` (`AddInvitation`): invitar por
//! ligazón (e mandala por email cun provedor de notificacións) ou, en self-hosted, crear o
//! usuario con credenciais iniciais.
//!
//! `notification.getEmailProviders` chámase aquí directamente porque o router de
//! notificacións o porta outra rama.

use std::rc::Rc;

use dokploy_api::routers::proprietary::custom_role;
use dokploy_api::routers::{organization, user};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::settings::profile::profile_form::{
    STRONG_PASSWORD_MESSAGE, is_strong_password, is_valid_email,
};
use crate::components::dashboard::settings::shell;
use crate::components::dashboard::shared::{form, select_field};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::utils::{api, session};

pub type OnDone = Rc<dyn Fn(&mut Window, &mut App)>;

/// `notification.getEmailProviders` → `(notificationId, name)` para o selector.
fn email_providers(list: &[serde_json::Value]) -> Vec<(String, String)> {
    list.iter()
        .filter_map(|p| {
            let id = p.get("notificationId")?.as_str()?.to_string();
            let name = p.get("name").and_then(serde_json::Value::as_str).unwrap_or_default().to_string();
            Some((id, name))
        })
        .collect()
}

/// Erros do `superRefine` do modo "credentials".
#[derive(Debug, Default, PartialEq, Eq)]
pub struct CredentialErrors {
    pub password: Option<&'static str>,
    pub confirm: Option<&'static str>,
}

pub fn validate_credentials(password: &str, confirm: &str) -> CredentialErrors {
    let password_error = if password.is_empty() {
        Some("Password is required")
    } else if !is_strong_password(password) {
        Some(STRONG_PASSWORD_MESSAGE)
    } else {
        None
    };
    let confirm_error = if confirm.is_empty() {
        Some("Confirm password is required")
    } else if confirm.chars().count() < 8 {
        Some("Password must be at least 8 characters")
    } else if !password.is_empty() && password != confirm {
        Some("Passwords do not match")
    } else {
        None
    };
    CredentialErrors {
        password: password_error,
        confirm: confirm_error,
    }
}

pub struct AddInvitation {
    mode: Entity<select_field::State>,
    email: Entity<InputState>,
    role: Entity<select_field::State>,
    /// O rol tocouno o usuario (`dirtyFields.role`): non o pisa o `defaultRole`.
    role_dirty: bool,
    notification: Entity<select_field::State>,
    password: Entity<InputState>,
    confirm: Entity<InputState>,
    email_error: Option<&'static str>,
    credential_errors: CredentialErrors,
    error: Option<SharedString>,
    pending: bool,
    on_done: OnDone,
    _subscriptions: Vec<Subscription>,
}

/// `<Button><PlusIcon /> Add Invitation</Button>`
pub fn button(id: &'static str, on_done: OnDone) -> Button {
    Button::new(id)
        .on_click(move |_, window, cx| open(on_done.clone(), window, cx))
        .child(icon(Lucide::Plus))
        .child("Add Invitation")
}

fn open(on_done: OnDone, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| AddInvitation::new(on_done, window, cx));
    let mode = view.read(cx).mode.clone();
    window.open_dialog(cx, move |dialog, _, cx| {
        let credentials = select_field::value(&mode, cx) == "credentials";
        dialog
            .w(px(672.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Add Invitation"))
                    .child(form::description(if credentials {
                        "Create a user with initial credentials"
                    } else {
                        "Invite a new user"
                    })),
            )
            .child(view.clone())
    });
}

impl AddInvitation {
    fn new(on_done: OnDone, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mode = select_field::state(
            "invitation",
            [("invitation", "Invitation Link"), ("credentials", "Initial Credentials")],
            window,
            cx,
        );
        let role = select_field::state("member", [("member", "Member"), ("admin", "Admin")], window, cx);
        let notification = select_field::state("", Vec::<(String, String)>::new(), window, cx);
        let masked = |placeholder: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).masked(true).placeholder(placeholder))
        };
        let subs = vec![
            cx.subscribe(&mode, |_, _, _: &select_field::Event, cx| cx.notify()),
            cx.subscribe(&role, |this, _, _: &select_field::Event, cx| {
                this.role_dirty = true;
                cx.notify();
            }),
        ];

        // `api.customRole.all` + `api.organization.active` (defaultRole).
        let roles = api::call(cx, |c| async move { custom_role::all(&c).await });
        let active = api::call(cx, |c| async move { organization::active(&c).await });
        let target = role.clone();
        cx.spawn_in(window, async move |this, cx| {
            let roles = roles.await.unwrap_or_default();
            let default_role = active.await.ok().flatten().and_then(|o| o.default_role);
            this.update_in(cx, |this, window, cx| {
                let mut options: Vec<(String, String)> =
                    vec![("member".into(), "Member".into()), ("admin".into(), "Admin".into())];
                options.extend(roles.into_iter().map(|r| (r.role.clone(), r.role)));
                let current = select_field::value(&target, cx);
                select_field::set_options(&target, options, window, cx);
                let value = match default_role.filter(|r| r != "owner" && !this.role_dirty) {
                    Some(role) => role,
                    None => current,
                };
                select_field::set_value(&target, &value, window, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();

        if !session::session(cx).read(cx).is_cloud {
            let providers = api::call(cx, |c| async move {
                c.query::<Vec<serde_json::Value>>("notification.getEmailProviders").await
            });
            let target = notification.clone();
            cx.spawn_in(window, async move |_, cx| {
                if let Ok(list) = providers.await {
                    cx.update(|window, cx| {
                        select_field::set_options(&target, email_providers(&list), window, cx);
                    })
                    .ok();
                }
            })
            .detach();
        }

        Self {
            mode,
            email: cx.new(|cx| InputState::new(window, cx).placeholder("email@dokploy.com")),
            role,
            role_dirty: false,
            notification,
            password: masked("Enter initial password", window, cx),
            confirm: masked("Confirm initial password", window, cx),
            email_error: None,
            credential_errors: CredentialErrors::default(),
            error: None,
            pending: false,
            on_done,
            _subscriptions: subs,
        }
    }

    fn mode(&self, cx: &App) -> String {
        if session::session(cx).read(cx).is_cloud {
            "invitation".into()
        } else {
            select_field::value(&self.mode, cx)
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let mode = self.mode(cx);
        let email = form::value(&self.email, cx).trim().to_string();
        let role = select_field::value(&self.role, cx);
        self.email_error = if email.is_empty() {
            Some("Email is required")
        } else if !is_valid_email(&email) {
            Some("Invalid email")
        } else {
            None
        };
        let credentials = mode == "credentials";
        self.credential_errors = if credentials {
            validate_credentials(&form::value(&self.password, cx), &form::value(&self.confirm, cx))
        } else {
            CredentialErrors::default()
        };
        if self.email_error.is_some() || self.credential_errors != CredentialErrors::default() || role.is_empty() {
            cx.notify();
            return;
        }
        let email = email.to_lowercase();
        let password = form::value(&self.password, cx);
        let notification_id = select_field::value(&self.notification, cx);
        let is_cloud = session::session(cx).read(cx).is_cloud;
        self.pending = true;
        self.error = None;
        cx.notify();

        // `Ok(Some(error))`: a invitación creouse pero o email fallou (só toast).
        let request = api::call(cx, move |c| async move {
            if credentials {
                user::create_user_with_credentials(&c, &email, &password, &role).await?;
                return Ok(("User created with initial credentials".to_string(), None));
            }
            let invitation = organization::invite_member(&c, &email, &role).await?;
            if !is_cloud && !notification_id.is_empty() {
                return Ok(match user::send_invitation(&c, &invitation.id, &notification_id).await {
                    Ok(()) => ("Invitation created and email sent".to_string(), None),
                    Err(err) => (String::new(), Some(err.to_string())),
                });
            }
            Ok(("Invitation created".to_string(), None))
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok((message, send_error)) => {
                        match send_error {
                            Some(err) => sonner::error(err, cx),
                            None => sonner::success(message, None, cx),
                        };
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        let message = shell::error_message(&err);
                        sonner::error(message.clone(), cx);
                        this.error = Some(message.into());
                    }
                }
                // `finally`: invalida invitacións e usuarios.
                (this.on_done)(window, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for AddInvitation {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_cloud = session::session(cx).read(cx).is_cloud;
        let mode = self.mode(cx);
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .when(!is_cloud, |el| {
                el.child(form::item(
                    form::label("Invite Method"),
                    select_field::select(&self.mode, "Select invite method"),
                    Some("Choose between invitation link flow or direct credentials provisioning"),
                    None,
                ))
            })
            .child(form::item(
                form::label("Email"),
                form::input(&self.email),
                Some("This will be the email of the new user"),
                self.email_error.map(SharedString::from),
            ))
            .child(form::item(
                form::label("Role"),
                select_field::select(&self.role, "Select a role"),
                Some("Select the role for the new user"),
                None,
            ))
            .when(!is_cloud && mode == "invitation", |el| {
                el.child(form::item(
                    form::label("Email Provider"),
                    select_field::select(&self.notification, "Select an email provider"),
                    Some("Select the email provider to send the invitation"),
                    None,
                ))
            })
            .when(!is_cloud && mode == "credentials", |el| {
                el.child(form::item(
                    form::label("Password"),
                    form::input(&self.password),
                    Some("The user can sign in with this password immediately"),
                    self.credential_errors.password.map(SharedString::from),
                ))
                .child(form::item(
                    form::label("Confirm Password"),
                    form::input(&self.confirm),
                    None,
                    self.credential_errors.confirm.map(SharedString::from),
                ))
            })
            .child(
                div().flex().w_full().justify_end().child(
                    Button::new("create-invitation")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child("Create"),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{CredentialErrors, validate_credentials};

    #[test]
    fn credentials_like_super_refine() {
        assert_eq!(validate_credentials("Abcdef1!", "Abcdef1!"), CredentialErrors::default());
        assert_eq!(validate_credentials("", "").password, Some("Password is required"));
        assert_eq!(validate_credentials("Abcdef1!", "Abcdef1?").confirm, Some("Passwords do not match"));
        assert_eq!(validate_credentials("Abcdef1!", "short").confirm, Some("Password must be at least 8 characters"));
    }
}
