//! ≈ `components/dashboard/settings/git/bitbucket/add-bitbucket-provider.tsx`: provedor
//! Bitbucket cun API Token (sen OAuth: todo se pecha dende aquí).

use dokploy_api::routers::bitbucket;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::settings::git::dialog::{self, Errors, OnSaved};
use crate::components::dashboard::shared::form;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::color;
use crate::utils::{api, session};

/// `blue-700` / `blue-600` de Tailwind v4.
fn blue_700() -> Hsla {
    rgb(0x1447e6).into()
}
fn blue_600() -> Hsla {
    rgb(0x155dfc).into()
}

const API_TOKENS_URL: &str = "https://id.atlassian.com/manage-profile/security/api-tokens";

/// O botón "Bitbucket" (`bg-blue-700 text-white hover:bg-blue-600`).
pub fn trigger(on_saved: OnSaved) -> Stateful<Div> {
    dialog::add_button(
        "add-bitbucket-provider",
        "bitbucket",
        "Bitbucket",
        Some((blue_700(), blue_600())),
        move |_, window, cx| {
            let on_saved = on_saved.clone();
            let view = cx.new(|cx| AddBitbucketProvider::new(on_saved, window, cx));
            dialog::open(view, px(672.), "Bitbucket Provider", Some("bitbucket"), None, window, cx);
        },
    )
}

pub struct AddBitbucketProvider {
    name: Entity<InputState>,
    username: Entity<InputState>,
    email: Entity<InputState>,
    api_token: Entity<InputState>,
    workspace_name: Entity<InputState>,
    errors: Errors,
    error: Option<SharedString>,
    submitting: bool,
    on_saved: OnSaved,
}

impl AddBitbucketProvider {
    fn new(on_saved: OnSaved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut input = |placeholder: &'static str| cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        Self {
            name: input("Your Bitbucket Provider, eg: my-personal-account"),
            username: input("Your Bitbucket username"),
            email: input("Your Bitbucket email"),
            api_token: input("Paste your Bitbucket API token"),
            workspace_name: input("For organization accounts"),
            errors: Errors::new(),
            error: None,
            submitting: false,
            on_saved,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let v = |s: &Entity<InputState>| form::value(s, cx);
        let (name, username, email, api_token, workspace_name) = (
            v(&self.name),
            v(&self.username),
            v(&self.email),
            v(&self.api_token),
            v(&self.workspace_name),
        );
        self.errors.clear();
        dialog::required(&mut self.errors, "name", &name, "Name is required");
        dialog::required(&mut self.errors, "username", &username, "Username is required");
        // `z.string().email().optional()`: o formulario parte de "", así que tamén falla baleiro.
        if !dialog::is_email(&email) {
            self.errors.insert("email", "Invalid email address".into());
        }
        dialog::required(&mut self.errors, "apiToken", &api_token, "API Token is required");
        if !self.errors.is_empty() || self.submitting {
            cx.notify();
            return;
        }
        self.submitting = true;
        // `authId: auth?.id`: obrigatorio no schema pero o servizo non o usa.
        let auth_id = session::session(cx)
            .read(cx)
            .auth
            .as_ref()
            .map(|a| a.user.id.clone())
            .unwrap_or_default();
        let input = bitbucket::CreateBitbucket {
            bitbucket_username: username,
            api_token,
            bitbucket_workspace_name: workspace_name,
            auth_id,
            name,
            bitbucket_email: email,
        };
        let request = api::call(cx, move |c| async move { bitbucket::create(&c, &input).await });
        dialog::run(window, cx, request, |this: &mut Self, result, window, cx| {
            this.submitting = false;
            match result {
                Ok(()) => {
                    (this.on_saved)(window, cx);
                    sonner::success("Bitbucket configured successfully", None, cx);
                    window.close_dialog(cx);
                }
                Err(err) => {
                    this.error = Some(dialog::error_message(&err));
                    sonner::error("Error configuring Bitbucket", cx);
                }
            }
        });
        cx.notify();
    }
}

/// `list-disc list-inside ml-4 text-sm text-muted-foreground`
fn bullets(items: &[&'static str]) -> Div {
    div()
        .ml_4()
        .flex()
        .flex_col()
        .text_sm()
        .text_color(color::muted_foreground())
        .children(items.iter().map(|text| dialog::list_item("•", *text)))
}

impl Render for AddBitbucketProvider {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let error = |key: &str| self.errors.get(key).cloned();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(alert_block(
                AlertType::Warning,
                "Bitbucket App Passwords are deprecated for new providers. Use an API Token instead. Existing providers with App Passwords will continue to work until 9th June 2026.",
            ))
            .child(
                div()
                    .mt_1()
                    .flex()
                    .items_center()
                    .text_sm()
                    .child("Manage tokens in")
                    .child(
                        div()
                            .id("bitbucket-api-tokens")
                            .ml_1()
                            .flex()
                            .items_center()
                            .gap_1()
                            .cursor_pointer()
                            .on_click(|_, _, cx| cx.open_url(API_TOKENS_URL))
                            .child("Bitbucket settings")
                            .child(icon(Lucide::ExternalLink).text_color(color::primary())),
                    ),
            )
            .child(bullets(&[
                "Click on Create API token with scopes",
                "Select the expiration date (Max 1 year)",
                "Select Bitbucket product.",
            ]))
            .child(dialog::muted("Select the following scopes:"))
            .child(bullets(&[
                "read:repository:bitbucket",
                "read:pullrequest:bitbucket",
                "read:webhook:bitbucket",
                "read:workspace:bitbucket",
                "write:webhook:bitbucket",
            ]))
            .child(form::item(form::label("Name"), form::input(&self.name), None, error("name")))
            .child(form::item(
                form::label("Bitbucket Username"),
                form::input(&self.username),
                None,
                error("username"),
            ))
            .child(form::item(form::label("Bitbucket Email"), form::input(&self.email), None, error("email")))
            .child(form::item(form::label("API Token"), form::input(&self.api_token), None, error("apiToken")))
            .child(form::item(
                form::label("Workspace Name (optional)"),
                form::input(&self.workspace_name),
                None,
                None,
            ))
            .child(
                Button::new("configure-bitbucket")
                    .loading(self.submitting)
                    .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                    .child("Configure Bitbucket"),
            )
    }
}
