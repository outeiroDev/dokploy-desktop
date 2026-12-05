//! ≈ `components/dashboard/settings/git/gitlab/edit-gitlab-provider.tsx`

use dokploy_api::routers::gitlab;
use dokploy_api::schema::gitlab::Gitlab;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::settings::git::dialog::{self, Errors, OnSaved};
use crate::components::dashboard::shared::form;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::sonner;
use crate::utils::api;

/// O botón de editar (`PenBoxIcon`).
pub fn trigger(gitlab_id: String, on_saved: OnSaved) -> Button {
    dialog::edit_button(SharedString::from(format!("edit-gitlab-{gitlab_id}")), move |_, window, cx| {
        let (id, on_saved) = (gitlab_id.clone(), on_saved.clone());
        let view = cx.new(|cx| EditGitlabProvider::new(id, on_saved, window, cx));
        dialog::open(view, px(672.), "Update GitLab", Some("gitlab"), None, window, cx);
    })
}

pub struct EditGitlabProvider {
    gitlab_id: String,
    gitlab: Option<Gitlab>,
    name: Entity<InputState>,
    gitlab_url: Entity<InputState>,
    gitlab_internal_url: Entity<InputState>,
    group_name: Entity<InputState>,
    errors: Errors,
    error: Option<SharedString>,
    submitting: bool,
    testing: bool,
    on_saved: OnSaved,
}

impl EditGitlabProvider {
    fn new(gitlab_id: String, on_saved: OnSaved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut input = |placeholder: &'static str| cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let name = input("Random Name eg(my-personal-account)");
        let gitlab_url = input("https://gitlab.com");
        let gitlab_internal_url = input("http://gitlab:80");
        let group_name = input("For organization/group access use the slug name of the group eg: my-org");

        let id = gitlab_id.clone();
        let request = api::call(cx, move |c| async move { gitlab::one(&c, &id).await });
        dialog::run(window, cx, request, |this: &mut Self, result, window, cx| {
            if let Ok(g) = result {
                let set = |state: &Entity<InputState>, value: String, window: &mut Window, cx: &mut Context<Self>| {
                    state.update(cx, |s, cx| s.set_value(value, window, cx));
                };
                set(&this.group_name, g.group_name.clone().unwrap_or_default(), window, cx);
                set(&this.name, g.git_provider.name.clone(), window, cx);
                set(&this.gitlab_url, g.gitlab_url.clone().unwrap_or_default(), window, cx);
                set(&this.gitlab_internal_url, g.gitlab_internal_url.clone().unwrap_or_default(), window, cx);
                this.gitlab = Some(g);
            }
        });
        Self {
            gitlab_id,
            gitlab: None,
            name,
            gitlab_url,
            gitlab_internal_url,
            group_name,
            errors: Errors::new(),
            error: None,
            submitting: false,
            testing: false,
            on_saved,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = form::value(&self.name, cx);
        let gitlab_url = form::value(&self.gitlab_url, cx);
        let internal = form::value(&self.gitlab_internal_url, cx);
        let group_name = form::value(&self.group_name, cx);
        self.errors.clear();
        dialog::required(&mut self.errors, "name", &name, "Name is required");
        if !dialog::is_url(&gitlab_url) {
            self.errors.insert("gitlabUrl", "Invalid Gitlab URL".into());
        }
        let gitlab_internal_url = dialog::internal_url(&mut self.errors, "gitlabInternalUrl", &internal);
        if !self.errors.is_empty() || self.submitting {
            cx.notify();
            return;
        }
        self.submitting = true;
        let input = gitlab::UpdateGitlab {
            gitlab_id: self.gitlab_id.clone(),
            git_provider_id: self.gitlab.as_ref().map(|g| g.git_provider_id.clone()).unwrap_or_default(),
            group_name,
            name,
            gitlab_url,
            gitlab_internal_url,
        };
        let request = api::call(cx, move |c| async move { gitlab::update(&c, &input).await });
        dialog::run(window, cx, request, |this: &mut Self, result, window, cx| {
            this.submitting = false;
            match result {
                Ok(()) => {
                    (this.on_saved)(window, cx);
                    sonner::success("Gitlab updated successfully", None, cx);
                    window.close_dialog(cx);
                }
                Err(err) => {
                    this.error = Some(dialog::error_message(&err));
                    sonner::error("Error updating Gitlab", cx);
                }
            }
        });
        cx.notify();
    }

    fn test_connection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.testing = true;
        let id = self.gitlab_id.clone();
        let group_name = form::value(&self.group_name, cx);
        let request = api::call(cx, move |c| async move { gitlab::test_connection(&c, &id, &group_name).await });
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

impl Render for EditGitlabProvider {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let error = |key: &str| self.errors.get(key).cloned();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(form::item(form::label("Name"), form::input(&self.name), None, error("name")))
            .child(form::item(form::label("Gitlab Url"), form::input(&self.gitlab_url), None, error("gitlabUrl")))
            .child(form::item(
                form::label("Internal URL (Optional)"),
                form::input(&self.gitlab_internal_url),
                Some(
                    "Use when GitLab runs on the same instance as Dokploy. Used for OAuth token exchange to reach GitLab via internal network (e.g. Docker service name).",
                ),
                error("gitlabInternalUrl"),
            ))
            .child(form::item(
                form::label("Group Name (Optional, Comma-Separated List)"),
                form::input(&self.group_name),
                None,
                None,
            ))
            .child(
                div()
                    .flex()
                    .w_full()
                    .justify_between()
                    .gap_4()
                    .mt_4()
                    .child(
                        Button::new("gitlab-test-connection")
                            .variant(Variant::Secondary)
                            .loading(self.testing)
                            .on_click(cx.listener(|this, _, window, cx| this.test_connection(window, cx)))
                            .child("Test Connection"),
                    )
                    .child(
                        Button::new("gitlab-update")
                            .loading(self.submitting)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .child("Update"),
                    ),
            )
    }
}
