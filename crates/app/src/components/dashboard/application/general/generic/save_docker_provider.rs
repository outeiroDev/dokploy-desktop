//! ≈ `components/dashboard/application/general/generic/save-docker-provider.tsx`:
//! imaxe Docker e credenciais do rexistro.

use dokploy_api::routers::application;
use dokploy_api::schema::application::Application;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::json;

use crate::components::dashboard::application::application_query::{self, ApplicationQuery};
use crate::components::dashboard::application::form;
use crate::components::ui::button::Button;
use crate::components::ui::sonner;
use crate::utils::api;

pub struct SaveDockerProvider {
    application_id: String,
    query: Entity<ApplicationQuery>,
    docker_image: Entity<InputState>,
    registry_url: Entity<InputState>,
    username: Entity<InputState>,
    password: Entity<InputState>,
    image_error: bool,
    submitting: bool,
    loaded: bool,
    _sub: Subscription,
}

impl SaveDockerProvider {
    pub fn new(application_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = application_query::get(&application_id, cx);
        let sub = cx.observe_in(&query, window, |this, query, window, cx| {
            if !this.loaded
                && let Some(app) = query.read(cx).data().cloned()
            {
                this.reset(&app, window, cx);
            }
        });
        let password = cx.new(|cx| InputState::new(window, cx).placeholder("Password").masked(true));
        let mut this = Self {
            application_id,
            query: query.clone(),
            docker_image: form::input_state("E.g. registry.example.com/app:latest", window, cx),
            registry_url: form::input_state("E.g. registry.example.com", window, cx),
            username: form::input_state("Username", window, cx),
            password,
            image_error: false,
            submitting: false,
            loaded: false,
            _sub: sub,
        };
        if let Some(app) = query.read(cx).data().cloned() {
            this.reset(&app, window, cx);
        }
        this
    }

    fn reset(&mut self, app: &Application, window: &mut Window, cx: &mut Context<Self>) {
        self.loaded = true;
        form::set_input(&self.docker_image, app.docker_image.clone().unwrap_or_default(), window, cx);
        form::set_input(&self.password, app.password.clone().unwrap_or_default(), window, cx);
        form::set_input(&self.username, app.username.clone().unwrap_or_default(), window, cx);
        form::set_input(&self.registry_url, app.registry_url.clone().unwrap_or_default(), window, cx);
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let image = form::input_value(&self.docker_image, cx);
        self.image_error = image.is_empty();
        if self.image_error || self.submitting {
            cx.notify();
            return;
        }
        let or_null = |s: String| if s.is_empty() { None } else { Some(s) };
        let input = json!({
            "dockerImage": image,
            "password": or_null(self.password.read(cx).value().to_string()),
            "applicationId": self.application_id,
            "username": or_null(self.username.read(cx).value().to_string()),
            "registryUrl": or_null(self.registry_url.read(cx).value().to_string()),
        });
        self.submitting = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { application::save_provider(&c, "Docker", &input).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.submitting = false;
                match result {
                    Ok(()) => {
                        sonner::success("Docker Provider Saved", None, cx);
                        application_query::refetch(&this.query, cx);
                    }
                    Err(_) => {
                        sonner::error("Error saving the Docker provider", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// Etiqueta con descrición debaixo (`space-y-0.5`).
fn labelled(label: &'static str, description: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_0p5()
        .child(form::label(label))
        .child(form::description(description))
}

impl Render for SaveDockerProvider {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let row = |a: Div, b: Div| div().flex().gap_4().child(a.flex_1()).child(b.flex_1());
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(row(
                form::item()
                    .child(labelled("Docker Image", "Include the registry unless it's a Docker Hub image."))
                    .child(form::text_input(&self.docker_image))
                    .when(self.image_error, |el| el.child(form::message("Docker image is required"))),
                form::item()
                    .child(labelled("Registry URL", "Only used to log in. It isn't added to the image URL."))
                    .child(form::text_input(&self.registry_url)),
            ))
            .child(row(
                form::text_field("Username", &self.username, None),
                form::text_field("Password", &self.password, None),
            ))
            .child(
                div().flex().justify_end().child(
                    Button::new("save-docker-provider")
                        .loading(self.submitting)
                        .on_click(cx.listener(|this, _, _, cx| this.submit(cx)))
                        .child("Save"),
                ),
            )
    }
}
