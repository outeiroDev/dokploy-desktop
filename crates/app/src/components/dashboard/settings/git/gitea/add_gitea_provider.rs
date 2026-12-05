//! ≈ `components/dashboard/settings/git/gitea/add-gitea-provider.tsx`: rexistra a
//! aplicación OAuth2 de Gitea e abre a autorización no navegador do sistema
//! (`window.open(getGiteaOAuthUrl(giteaId))`).

use dokploy_api::routers::gitea;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::get_gitea_oauth_url;
use crate::components::dashboard::settings::git::dialog::{self, Errors, OnSaved};
use crate::components::dashboard::shared::form;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::sonner;
use crate::globals::color;
use crate::utils::api;

/// `green-700` / `green-500` de Tailwind v4.
fn green_700() -> Hsla {
    rgb(0x008236).into()
}

/// O botón "Gitea" (`bg-green-700 text-white hover:bg-green-500`).
pub fn trigger(on_saved: OnSaved) -> Stateful<Div> {
    dialog::add_button(
        "add-gitea-provider",
        "gitea",
        "Gitea",
        Some((green_700(), color::green_500())),
        move |_, window, cx| {
            let on_saved = on_saved.clone();
            let view = cx.new(|cx| AddGiteaProvider::new(on_saved, window, cx));
            dialog::open(view, px(672.), "Gitea Provider", Some("gitea"), None, window, cx);
        },
    )
}

pub struct AddGiteaProvider {
    name: Entity<InputState>,
    gitea_url: Entity<InputState>,
    gitea_internal_url: Entity<InputState>,
    client_id: Entity<InputState>,
    client_secret: Entity<InputState>,
    webhook_url: String,
    errors: Errors,
    error: Option<SharedString>,
    submitting: bool,
    on_saved: OnSaved,
    _subscription: Subscription,
}

impl AddGiteaProvider {
    fn new(on_saved: OnSaved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut input = |placeholder: &'static str| cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let name = input("Random Name eg(my-personal-account)");
        let gitea_internal_url = input("http://gitea:3000");
        let client_id = input("Client ID");
        let gitea_url = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("https://gitea.com/")
                .default_value("https://gitea.com")
        });
        let client_secret = cx.new(|cx| InputState::new(window, cx).placeholder("Client Secret").masked(true));
        let _subscription = cx.subscribe(&gitea_url, |_, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                cx.notify();
            }
        });
        Self {
            name,
            gitea_url,
            gitea_internal_url,
            client_id,
            client_secret,
            webhook_url: format!("{}/api/providers/gitea/callback", api::base_url(cx)),
            errors: Errors::new(),
            error: None,
            submitting: false,
            on_saved,
            _subscription,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let v = |s: &Entity<InputState>| form::value(s, cx);
        let (name, gitea_url, internal, client_id, client_secret) = (
            v(&self.name),
            v(&self.gitea_url),
            v(&self.gitea_internal_url),
            v(&self.client_id),
            v(&self.client_secret),
        );
        self.errors.clear();
        dialog::required(&mut self.errors, "name", &name, "Name is required");
        dialog::required(&mut self.errors, "giteaUrl", &gitea_url, "Gitea URL is required");
        let gitea_internal_url = dialog::internal_url(&mut self.errors, "giteaInternalUrl", &internal);
        dialog::required(&mut self.errors, "clientId", &client_id, "Client ID is required");
        dialog::required(&mut self.errors, "clientSecret", &client_secret, "Client Secret is required");
        if !self.errors.is_empty() || self.submitting {
            cx.notify();
            return;
        }
        self.submitting = true;
        let input = gitea::CreateGitea {
            client_id,
            client_secret,
            name,
            redirect_uri: self.webhook_url.clone(),
            gitea_url,
            gitea_internal_url,
            organization_name: None,
        };
        let request = api::call(cx, move |c| async move { gitea::create(&c, &input).await });
        dialog::run(window, cx, request, |this: &mut Self, result, window, cx| {
            this.submitting = false;
            match result {
                Ok(created) if created.gitea_id.is_empty() => {
                    sonner::error("Failed to get Gitea ID from response", cx);
                }
                Ok(created) => {
                    cx.open_url(&get_gitea_oauth_url(&api::base_url(cx), &created.gitea_id));
                    (this.on_saved)(window, cx);
                    sonner::success("Gitea provider created successfully", None, cx);
                    window.close_dialog(cx);
                }
                Err(err) => {
                    let message = dialog::error_message(&err);
                    sonner::error(format!("Error configuring Gitea: {message}"), cx);
                    this.error = Some(message);
                }
            }
        });
        cx.notify();
    }
}

impl Render for AddGiteaProvider {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings_url = format!("{}/user/settings/applications", form::value(&self.gitea_url, cx));
        let error = |key: &str| self.errors.get(key).cloned();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(dialog::muted(
                "To integrate your Gitea account, you need to create a new application in your Gitea settings. Follow these steps:",
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .text_sm()
                    .text_color(color::muted_foreground())
                    .child(dialog::list_item(
                        "1.",
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .items_center()
                            .child("Go to your Gitea settings")
                            .child(dialog::external_link("gitea-settings-link", settings_url)),
                    ))
                    .child(dialog::list_item("2.", "Navigate to Applications -> Create new OAuth2 Application"))
                    .child(dialog::list_item(
                        "3.",
                        div()
                            .flex()
                            .flex_col()
                            .child("Create a new application with the following details:")
                            .child(
                                div()
                                    .ml_4()
                                    .child(dialog::list_item("•", "Name: Dokploy"))
                                    .child(dialog::list_item(
                                        "•",
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .gap_1()
                                            .child("Redirect URI:")
                                            .child(div().text_color(color::primary()).child(self.webhook_url.clone())),
                                    )),
                            ),
                    ))
                    .child(dialog::list_item(
                        "4.",
                        "After creating, you'll receive an ID and Secret, copy them and paste them below.",
                    )),
            )
            .child(form::item(form::label("Name"), form::input(&self.name), None, error("name")))
            .child(form::item(form::label("Gitea URL"), form::input(&self.gitea_url), None, error("giteaUrl")))
            .child(form::item(
                form::label("Internal URL (Optional)"),
                form::input(&self.gitea_internal_url),
                Some(
                    "Use when Gitea runs on the same instance as Dokploy. Used for OAuth token exchange to reach Gitea via internal network (e.g. Docker service name).",
                ),
                error("giteaInternalUrl"),
            ))
            .child(form::item(
                form::label("Redirect URI"),
                form::disabled_input(self.webhook_url.clone(), false),
                None,
                None,
            ))
            .child(form::item(form::label("Client ID"), form::input(&self.client_id), None, error("clientId")))
            .child(form::item(
                form::label("Client Secret"),
                form::input(&self.client_secret),
                None,
                error("clientSecret"),
            ))
            .child(
                Button::new("configure-gitea")
                    .loading(self.submitting)
                    .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                    .child("Configure Gitea App"),
            )
    }
}
