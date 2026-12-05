//! ≈ `components/dashboard/settings/git/bitbucket/edit-bitbucket-provider.tsx`

use dokploy_api::routers::bitbucket;
use dokploy_api::schema::bitbucket::Bitbucket;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::settings::git::dialog::{self, Errors, OnSaved};
use crate::components::dashboard::shared::form;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::sonner;
use crate::globals::color;
use crate::utils::api;

/// O botón de editar (`PenBoxIcon`).
pub fn trigger(bitbucket_id: String, on_saved: OnSaved) -> Button {
    dialog::edit_button(SharedString::from(format!("edit-bitbucket-{bitbucket_id}")), move |_, window, cx| {
        let (id, on_saved) = (bitbucket_id.clone(), on_saved.clone());
        let view = cx.new(|cx| EditBitbucketProvider::new(id, on_saved, window, cx));
        dialog::open(view, px(672.), "Update Bitbucket", Some("bitbucket"), None, window, cx);
    })
}

pub struct EditBitbucketProvider {
    bitbucket_id: String,
    bitbucket: Option<Bitbucket>,
    name: Entity<InputState>,
    username: Entity<InputState>,
    email: Entity<InputState>,
    workspace_name: Entity<InputState>,
    api_token: Entity<InputState>,
    app_password: Entity<InputState>,
    errors: Errors,
    error: Option<SharedString>,
    submitting: bool,
    testing: bool,
    on_saved: OnSaved,
}

impl EditBitbucketProvider {
    fn new(bitbucket_id: String, on_saved: OnSaved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut input = |placeholder: &'static str, masked: bool| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).masked(masked))
        };
        let name = input("Random Name eg(my-personal-account)", false);
        let username = input("Your Bitbucket username", false);
        let email = input("Your Bitbucket email address", false);
        let workspace_name = input("For organization accounts", false);
        let api_token = input("Enter your Bitbucket API Token", true);
        let app_password = input("Enter your Bitbucket App Password", true);

        let id = bitbucket_id.clone();
        let request = api::call(cx, move |c| async move { bitbucket::one(&c, &id).await });
        dialog::run(window, cx, request, |this: &mut Self, result, window, cx| {
            if let Ok(b) = result {
                let set = |state: &Entity<InputState>, value: Option<String>, window: &mut Window, cx: &mut Context<Self>| {
                    state.update(cx, |s, cx| s.set_value(value.unwrap_or_default(), window, cx));
                };
                set(&this.username, b.bitbucket_username.clone(), window, cx);
                set(&this.email, b.bitbucket_email.clone(), window, cx);
                set(&this.workspace_name, b.bitbucket_workspace_name.clone(), window, cx);
                set(&this.name, Some(b.git_provider.name.clone()), window, cx);
                set(&this.api_token, b.api_token.clone(), window, cx);
                set(&this.app_password, b.app_password.clone(), window, cx);
                this.bitbucket = Some(b);
            }
        });
        Self {
            bitbucket_id,
            bitbucket: None,
            name,
            username,
            email,
            workspace_name,
            api_token,
            app_password,
            errors: Errors::new(),
            error: None,
            submitting: false,
            testing: false,
            on_saved,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let v = |s: &Entity<InputState>| form::value(s, cx);
        let (name, username, email, workspace_name, api_token, app_password) = (
            v(&self.name),
            v(&self.username),
            v(&self.email),
            v(&self.workspace_name),
            v(&self.api_token),
            v(&self.app_password),
        );
        self.errors.clear();
        dialog::required(&mut self.errors, "name", &name, "Name is required");
        dialog::required(&mut self.errors, "username", &username, "Username is required");
        if !dialog::is_email(&email) {
            self.errors.insert("email", "Invalid email address".into());
        }
        if !self.errors.is_empty() || self.submitting {
            cx.notify();
            return;
        }
        self.submitting = true;
        let input = bitbucket::UpdateBitbucket {
            bitbucket_id: self.bitbucket_id.clone(),
            git_provider_id: self.bitbucket.as_ref().map(|b| b.git_provider_id.clone()).unwrap_or_default(),
            bitbucket_username: username,
            bitbucket_email: email,
            bitbucket_workspace_name: workspace_name,
            name,
            api_token,
            app_password,
        };
        let request = api::call(cx, move |c| async move { bitbucket::update(&c, &input).await });
        dialog::run(window, cx, request, |this: &mut Self, result, window, cx| {
            this.submitting = false;
            match result {
                Ok(()) => {
                    (this.on_saved)(window, cx);
                    sonner::success("Bitbucket updated successfully", None, cx);
                    window.close_dialog(cx);
                }
                Err(err) => {
                    this.error = Some(dialog::error_message(&err));
                    sonner::error("Error updating Bitbucket", cx);
                }
            }
        });
        cx.notify();
    }

    /// Proba cos valores que hai no formulario (`form.watch`), non cos gardados.
    fn test_connection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.testing = true;
        let input = bitbucket::BitbucketTestConnection {
            bitbucket_id: self.bitbucket_id.clone(),
            bitbucket_username: form::value(&self.username, cx),
            bitbucket_email: form::value(&self.email, cx),
            workspace_name: form::value(&self.workspace_name, cx),
            api_token: form::value(&self.api_token, cx),
            app_password: form::value(&self.app_password, cx),
        };
        let request = api::call(cx, move |c| async move { bitbucket::test_connection(&c, &input).await });
        dialog::run(window, cx, request, |this: &mut Self, result, _, cx| {
            this.testing = false;
            match result {
                Ok(message) => _ = sonner::success(format!("Message: {message}"), None, cx),
                Err(err) => _ = sonner::error(format!("Error: {}", dialog::error_message(&err)), cx),
            }
        });
        cx.notify();
    }
}

impl Render for EditBitbucketProvider {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let error = |key: &str| self.errors.get(key).cloned();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(dialog::muted(
                "Update your Bitbucket authentication. Use API Token for enhanced security (recommended) or App Password for legacy support.",
            ))
            .child(form::item(form::label("Name"), form::input(&self.name), None, error("name")))
            .child(form::item(
                form::label("Bitbucket Username"),
                form::input(&self.username),
                None,
                error("username"),
            ))
            .child(form::item(
                form::label("Email (Required for API Tokens)"),
                form::input(&self.email),
                None,
                error("email"),
            ))
            .child(form::item(
                form::label("Workspace Name (Optional)"),
                form::input(&self.workspace_name),
                None,
                None,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .border_t_1()
                    .border_color(color::border())
                    .pt_4()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .mb_2()
                            .child("Authentication (Update to use API Token)"),
                    )
                    .child(form::item(
                        form::label("API Token (Recommended)"),
                        form::input(&self.api_token),
                        None,
                        None,
                    ))
                    .child(form::item(
                        form::label("App Password (Legacy - will be deprecated June 2026)"),
                        form::input(&self.app_password),
                        None,
                        None,
                    )),
            )
            .child(
                div()
                    .flex()
                    .w_full()
                    .justify_between()
                    .gap_4()
                    .mt_4()
                    .child(
                        Button::new("bitbucket-test-connection")
                            .variant(Variant::Secondary)
                            .loading(self.testing)
                            .on_click(cx.listener(|this, _, window, cx| this.test_connection(window, cx)))
                            .child("Test Connection"),
                    )
                    .child(
                        Button::new("bitbucket-update")
                            .loading(self.submitting)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .child("Update"),
                    ),
            )
    }
}
