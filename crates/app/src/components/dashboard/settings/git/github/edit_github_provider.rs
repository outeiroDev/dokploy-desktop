//! ≈ `components/dashboard/settings/git/github/edit-github-provider.tsx`: nome e app,
//! "Test Connection" e "Update".

use dokploy_api::routers::github;
use dokploy_api::schema::github::Github;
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
pub fn trigger(github_id: String, on_saved: OnSaved) -> Button {
    dialog::edit_button(SharedString::from(format!("edit-github-{github_id}")), move |_, window, cx| {
        let (id, on_saved) = (github_id.clone(), on_saved.clone());
        let view = cx.new(|cx| EditGithubProvider::new(id, on_saved, window, cx));
        dialog::open(view, px(672.), "Update Github", Some("github"), None, window, cx);
    })
}

pub struct EditGithubProvider {
    github_id: String,
    github: Option<Github>,
    name: Entity<InputState>,
    app_name: Entity<InputState>,
    errors: Errors,
    error: Option<SharedString>,
    submitting: bool,
    testing: bool,
    on_saved: OnSaved,
}

impl EditGithubProvider {
    fn new(github_id: String, on_saved: OnSaved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Random Name eg(my-personal-account)"));
        let app_name = cx.new(|cx| InputState::new(window, cx).placeholder("pp Name eg(my-personal)"));
        let id = github_id.clone();
        let request = api::call(cx, move |c| async move { github::one(&c, &id).await });
        dialog::run(window, cx, request, |this: &mut Self, result, window, cx| {
            if let Ok(g) = result {
                this.name.update(cx, |s, cx| s.set_value(g.git_provider.name.clone(), window, cx));
                this.app_name.update(cx, |s, cx| {
                    s.set_value(g.github_app_name.clone().unwrap_or_default(), window, cx)
                });
                this.github = Some(g);
            }
        });
        Self {
            github_id,
            github: None,
            name,
            app_name,
            errors: Errors::new(),
            error: None,
            submitting: false,
            testing: false,
            on_saved,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = form::value(&self.name, cx);
        let app_name = form::value(&self.app_name, cx);
        self.errors.clear();
        dialog::required(&mut self.errors, "name", &name, "Name is required");
        dialog::required(&mut self.errors, "appName", &app_name, "App Name is required");
        if !self.errors.is_empty() || self.submitting {
            cx.notify();
            return;
        }
        self.submitting = true;
        let input = github::UpdateGithub {
            github_id: self.github_id.clone(),
            name,
            git_provider_id: self.github.as_ref().map(|g| g.git_provider_id.clone()).unwrap_or_default(),
            github_app_name: app_name,
        };
        let request = api::call(cx, move |c| async move { github::update(&c, &input).await });
        dialog::run(window, cx, request, |this: &mut Self, result, window, cx| {
            this.submitting = false;
            match result {
                Ok(()) => {
                    (this.on_saved)(window, cx);
                    sonner::success("Github updated successfully", None, cx);
                    window.close_dialog(cx);
                }
                Err(err) => {
                    this.error = Some(dialog::error_message(&err));
                    sonner::error("Error updating Github", cx);
                }
            }
        });
        cx.notify();
    }

    fn test_connection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.testing = true;
        let id = self.github_id.clone();
        let request = api::call(cx, move |c| async move { github::test_connection(&c, &id).await });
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

impl Render for EditGithubProvider {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let github_url = self.github.as_ref().and_then(|g| g.github_url.clone()).unwrap_or_default();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(form::item(
                form::label("Name"),
                form::input(&self.name),
                None,
                self.errors.get("name").cloned(),
            ))
            .child(form::item(
                form::label("App Name"),
                form::input(&self.app_name),
                None,
                self.errors.get("appName").cloned(),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(form::label("GitHub URL"))
                    .child(form::disabled_input(github_url, false).opacity(1.))
                    .child(dialog::muted(
                        "Set when the app was created and not editable, the app credentials belong to this instance.",
                    ).text_xs()),
            )
            .child(
                div()
                    .flex()
                    .w_full()
                    .justify_between()
                    .gap_4()
                    .mt_4()
                    .child(
                        Button::new("github-test-connection")
                            .variant(Variant::Secondary)
                            .loading(self.testing)
                            .on_click(cx.listener(|this, _, window, cx| this.test_connection(window, cx)))
                            .child("Test Connection"),
                    )
                    .child(
                        Button::new("github-update")
                            .loading(self.submitting)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .child("Update"),
                    ),
            )
    }
}
