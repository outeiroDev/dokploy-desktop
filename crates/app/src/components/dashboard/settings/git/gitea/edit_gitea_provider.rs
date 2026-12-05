//! ≈ `components/dashboard/settings/git/gitea/edit-gitea-provider.tsx`
//!
//! Dokploy tamén le `?connected` / `?error` da URL ao volver do OAuth; aquí ese retorno
//! acaba no panel web, así que só se recarga a lista ao volver á xanela.

use dokploy_api::routers::gitea;
use dokploy_api::schema::gitea::Gitea;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::*;

use super::get_gitea_oauth_url;
use crate::components::dashboard::settings::git::dialog::{self, Errors, OnSaved};
use crate::components::dashboard::shared::form;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::sonner;
use crate::utils::api;

/// O botón de editar (`PenBoxIcon`).
pub fn trigger(gitea_id: String, on_saved: OnSaved) -> Button {
    dialog::edit_button(SharedString::from(format!("edit-gitea-{gitea_id}")), move |_, window, cx| {
        let (id, on_saved) = (gitea_id.clone(), on_saved.clone());
        let view = cx.new(|cx| EditGiteaProvider::new(id, on_saved, window, cx));
        dialog::open(
            view,
            px(512.),
            "Edit Gitea Provider",
            None,
            Some("Update your Gitea provider details."),
            window,
            cx,
        );
    })
}

pub struct EditGiteaProvider {
    gitea_id: String,
    gitea: Option<Gitea>,
    name: Entity<InputState>,
    gitea_url: Entity<InputState>,
    gitea_internal_url: Entity<InputState>,
    client_id: Entity<InputState>,
    client_secret: Entity<InputState>,
    errors: Errors,
    submitting: bool,
    testing: bool,
    on_saved: OnSaved,
}

impl EditGiteaProvider {
    fn new(gitea_id: String, on_saved: OnSaved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut input = |placeholder: &'static str, masked: bool| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).masked(masked))
        };
        let name = input("My Gitea", false);
        let gitea_url = input("https://gitea.example.com", false);
        let gitea_internal_url = input("http://gitea:3000", false);
        let client_id = input("Client ID", false);
        let client_secret = input("Client Secret", true);

        let id = gitea_id.clone();
        let request = api::call(cx, move |c| async move { gitea::one(&c, &id).await });
        dialog::run(window, cx, request, |this: &mut Self, result, window, cx| {
            if let Ok(g) = result {
                let set = |state: &Entity<InputState>, value: String, window: &mut Window, cx: &mut Context<Self>| {
                    state.update(cx, |s, cx| s.set_value(value, window, cx));
                };
                set(&this.name, g.git_provider.name.clone(), window, cx);
                let url = g.gitea_url.clone().filter(|u| !u.is_empty()).unwrap_or("https://gitea.com".into());
                set(&this.gitea_url, url, window, cx);
                set(&this.gitea_internal_url, g.gitea_internal_url.clone().unwrap_or_default(), window, cx);
                set(&this.client_id, g.client_id.clone().unwrap_or_default(), window, cx);
                set(&this.client_secret, g.client_secret.clone().unwrap_or_default(), window, cx);
                this.gitea = Some(g);
            }
        });
        Self {
            gitea_id,
            gitea: None,
            name,
            gitea_url,
            gitea_internal_url,
            client_id,
            client_secret,
            errors: Errors::new(),
            submitting: false,
            testing: false,
            on_saved,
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
        let input = gitea::UpdateGitea {
            gitea_id: self.gitea_id.clone(),
            git_provider_id: self.gitea.as_ref().map(|g| g.git_provider.git_provider_id.clone()).unwrap_or_default(),
            name,
            gitea_url,
            gitea_internal_url,
            client_id,
            client_secret,
        };
        let request = api::call(cx, move |c| async move { gitea::update(&c, &input).await });
        dialog::run(window, cx, request, |this: &mut Self, result, window, cx| {
            this.submitting = false;
            match result {
                Ok(()) => {
                    (this.on_saved)(window, cx);
                    sonner::success("Gitea provider updated successfully", None, cx);
                    window.close_dialog(cx);
                }
                Err(_) => _ = sonner::error("Error updating Gitea provider", cx),
            }
        });
        cx.notify();
    }

    /// Se falla, Dokploy ofrece "Authorize Now" no toast; aquí está o botón "Connect to Gitea".
    fn test_connection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.testing = true;
        let id = self.gitea_id.clone();
        let request = api::call(cx, move |c| async move { gitea::test_connection(&c, &id).await });
        dialog::run(window, cx, request, |this: &mut Self, result, _, cx| {
            this.testing = false;
            match result {
                Ok(message) => _ = sonner::success("Gitea Connection Verified", Some(message.into()), cx),
                Err(err) => {
                    sonner::error(format!("Gitea Not Connected: {}", dialog::error_message(&err)), cx);
                }
            }
        });
        cx.notify();
    }
}

impl Render for EditGiteaProvider {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let error = |key: &str| self.errors.get(key).cloned();
        let gitea_id = self.gitea_id.clone();
        div()
            .flex()
            .flex_col()
            .gap_4()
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
            .child(form::item(form::label("Client ID"), form::input(&self.client_id), None, error("clientId")))
            .child(form::item(
                form::label("Client Secret"),
                form::input(&self.client_secret),
                None,
                error("clientSecret"),
            ))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("gitea-test-connection")
                            .variant(Variant::Outline)
                            .loading(self.testing)
                            .on_click(cx.listener(|this, _, window, cx| this.test_connection(window, cx)))
                            .child("Test Connection"),
                    )
                    .child(
                        Button::new("gitea-connect")
                            .variant(Variant::Outline)
                            .on_click(move |_, _, cx| {
                                cx.open_url(&get_gitea_oauth_url(&api::base_url(cx), &gitea_id));
                            })
                            .child("Connect to Gitea"),
                    )
                    .child(
                        Button::new("gitea-save")
                            .loading(self.submitting)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .child("Save"),
                    ),
            )
    }
}
