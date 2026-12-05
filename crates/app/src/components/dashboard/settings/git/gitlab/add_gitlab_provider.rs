//! ≈ `components/dashboard/settings/git/gitlab/add-gitlab-provider.tsx`: rexistra a
//! aplicación OAuth de GitLab. A autorización ("Action Required" na lista) faise despois
//! no navegador.

use dokploy_api::routers::gitlab;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::settings::git::dialog::{self, Errors, OnSaved};
use crate::components::dashboard::shared::form;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::sonner;
use crate::globals::color;
use crate::utils::{api, session};

/// `purple-700` / `purple-600` de Tailwind v4.
fn purple_700() -> Hsla {
    rgb(0x8200db).into()
}
fn purple_600() -> Hsla {
    rgb(0x9810fa).into()
}

/// O botón "GitLab" (`bg-purple-700 text-white hover:bg-purple-600`).
pub fn trigger(on_saved: OnSaved) -> Stateful<Div> {
    dialog::add_button(
        "add-gitlab-provider",
        "gitlab",
        "GitLab",
        Some((purple_700(), purple_600())),
        move |_, window, cx| {
            let on_saved = on_saved.clone();
            let view = cx.new(|cx| AddGitlabProvider::new(on_saved, window, cx));
            dialog::open(view, px(672.), "GitLab Provider", Some("gitlab"), None, window, cx);
        },
    )
}

pub struct AddGitlabProvider {
    name: Entity<InputState>,
    gitlab_url: Entity<InputState>,
    gitlab_internal_url: Entity<InputState>,
    application_id: Entity<InputState>,
    application_secret: Entity<InputState>,
    group_name: Entity<InputState>,
    webhook_url: String,
    errors: Errors,
    error: Option<SharedString>,
    submitting: bool,
    on_saved: OnSaved,
    _subscription: Subscription,
}

impl AddGitlabProvider {
    fn new(on_saved: OnSaved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut input = |placeholder: &'static str| cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let name = input("Random Name eg(my-personal-account)");
        let gitlab_internal_url = input("http://gitlab:80");
        let application_id = input("Application ID");
        let group_name = input("For organization/group access use the slug name of the group eg: my-org");
        let gitlab_url = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("https://gitlab.com/")
                .default_value("https://gitlab.com")
        });
        let application_secret = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Application Secret")
                .masked(true)
        });
        // A ligazón aos axustes de GitLab segue o `gitlabUrl` (`form.watch`).
        let _subscription = cx.subscribe(&gitlab_url, |_, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                cx.notify();
            }
        });
        Self {
            name,
            gitlab_url,
            gitlab_internal_url,
            application_id,
            application_secret,
            group_name,
            webhook_url: format!("{}/api/providers/gitlab/callback", api::base_url(cx)),
            errors: Errors::new(),
            error: None,
            submitting: false,
            on_saved,
            _subscription,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let v = |s: &Entity<InputState>| form::value(s, cx);
        let (name, gitlab_url, internal, application_id, secret, group_name) = (
            v(&self.name),
            v(&self.gitlab_url),
            v(&self.gitlab_internal_url),
            v(&self.application_id),
            v(&self.application_secret),
            v(&self.group_name),
        );
        self.errors.clear();
        dialog::required(&mut self.errors, "name", &name, "Name is required");
        dialog::required(&mut self.errors, "gitlabUrl", &gitlab_url, "GitLab URL is required");
        let gitlab_internal_url = dialog::internal_url(&mut self.errors, "gitlabInternalUrl", &internal);
        dialog::required(&mut self.errors, "applicationId", &application_id, "Application ID is required");
        dialog::required(&mut self.errors, "applicationSecret", &secret, "Application Secret is required");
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
        let input = gitlab::CreateGitlab {
            application_id,
            secret,
            group_name,
            auth_id,
            name,
            redirect_uri: self.webhook_url.clone(),
            gitlab_url,
            gitlab_internal_url,
        };
        let request = api::call(cx, move |c| async move { gitlab::create(&c, &input).await });
        dialog::run(window, cx, request, |this: &mut Self, result, window, cx| {
            this.submitting = false;
            match result {
                Ok(()) => {
                    (this.on_saved)(window, cx);
                    sonner::success("GitLab created successfully", None, cx);
                    window.close_dialog(cx);
                }
                Err(err) => {
                    this.error = Some(dialog::error_message(&err));
                    sonner::error("Error configuring GitLab", cx);
                }
            }
        });
        cx.notify();
    }
}

impl Render for AddGitlabProvider {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings_url = format!("{}/-/profile/applications", form::value(&self.gitlab_url, cx));
        let error = |key: &str| self.errors.get(key).cloned();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(dialog::muted(
                "To integrate your GitLab account, you need to create a new application in your GitLab settings. Follow these steps:",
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
                            .child("Go to your GitLab profile settings")
                            .child(dialog::external_link("gitlab-settings-link", settings_url)),
                    ))
                    .child(dialog::list_item("2.", "Navigate to Applications"))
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
                                    ))
                                    .child(dialog::list_item("•", "Scopes: api, read_user, read_repository")),
                            ),
                    ))
                    .child(dialog::list_item(
                        "4.",
                        "After creating, you'll receive an Application ID and Secret, copy them and paste them below.",
                    )),
            )
            .child(form::item(form::label("Name"), form::input(&self.name), None, error("name")))
            .child(form::item(form::label("Gitlab URL"), form::input(&self.gitlab_url), None, error("gitlabUrl")))
            .child(form::item(
                form::label("Internal URL (Optional)"),
                form::input(&self.gitlab_internal_url),
                Some(
                    "Use when GitLab runs on the same instance as Dokploy. Used for OAuth token exchange to reach GitLab via internal network (e.g. Docker service name).",
                ),
                error("gitlabInternalUrl"),
            ))
            .child(form::item(
                form::label("Redirect URI"),
                form::disabled_input(self.webhook_url.clone(), false),
                None,
                None,
            ))
            .child(form::item(
                form::label("Application ID"),
                form::input(&self.application_id),
                None,
                error("applicationId"),
            ))
            .child(form::item(
                form::label("Application Secret"),
                form::input(&self.application_secret),
                None,
                error("applicationSecret"),
            ))
            .child(form::item(
                form::label("Group Name (Optional, Comma-Separated List)"),
                form::input(&self.group_name),
                None,
                None,
            ))
            .child(
                Button::new("configure-gitlab")
                    .loading(self.submitting)
                    .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                    .child("Configure GitLab App"),
            )
    }
}
