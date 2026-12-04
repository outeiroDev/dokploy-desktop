//! ≈ `advanced/security/handle-security.tsx`: diálogo para crear ou editar un basic auth.

use dokploy_api::routers::security;
use dokploy_api::schema::security::SecurityInput;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::advanced::form::{self, error_message};
use crate::components::dashboard::application::advanced::{ServiceData, reload};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::sonner;
use crate::utils::api;

pub struct HandleSecurity {
    service: Entity<ServiceData>,
    security_id: Option<String>,
    username: Entity<InputState>,
    password: Entity<InputState>,
    errors: [Option<SharedString>; 2],
    api_error: Option<SharedString>,
    pending: bool,
}

/// Abre o diálogo "Security".
pub fn open(service: Entity<ServiceData>, security_id: Option<String>, window: &mut Window, cx: &mut App) {
    let verb = if security_id.is_some() { "Update" } else { "Add" };
    let view = cx.new(|cx| HandleSecurity::new(service, security_id, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(512.))
            .title(form::dialog_title(
                "Security",
                Some(format!("{verb} security to your application").into()),
            ))
            .child(view.clone())
    });
}

impl HandleSecurity {
    fn new(service: Entity<ServiceData>, security_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let username = form::input_state("test1", window, cx);
        let password = cx.new(|cx| InputState::new(window, cx).placeholder("test").masked(true));
        if let Some(id) = security_id.clone() {
            let request = api::call(cx, move |c| async move { security::one(&c, &id).await });
            cx.spawn_in(window, async move |this, cx| {
                if let Ok(s) = request.await {
                    this.update_in(cx, |this, window, cx| {
                        form::set(&this.username, s.username.clone(), window, cx);
                        form::set(&this.password, s.password.clone(), window, cx);
                    })
                    .ok();
                }
            })
            .detach();
        }
        Self {
            service,
            security_id,
            username,
            password,
            errors: [None, None],
            api_error: None,
            pending: false,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (username, password) = (form::value(&self.username, cx), form::value(&self.password, cx));
        self.errors = [
            username.is_empty().then(|| "Username is required".into()),
            password.is_empty().then(|| "Password is required".into()),
        ];
        if self.errors.iter().any(Option::is_some) {
            cx.notify();
            return;
        }
        let editing = self.security_id.is_some();
        let input = SecurityInput {
            security_id: self.security_id.clone(),
            application_id: (!editing).then(|| self.service.read(cx).id.clone()),
            username,
            password,
        };
        self.pending = true;
        self.api_error = None;
        cx.notify();
        let request = api::call(cx, move |c| async move {
            if editing { security::update(&c, &input).await } else { security::create(&c, &input).await }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success(if editing { "Security Updated" } else { "Security Created" }, None, cx);
                        reload(&this.service, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        this.api_error = Some(error_message(&err).into());
                        sonner::error(
                            if editing { "Error updating the security" } else { "Error creating security" },
                            cx,
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for HandleSecurity {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = |t: &'static str| Some(form::label(t).into_any_element());
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.api_error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(form::item(label("Username"), form::input(&self.username), None, self.errors[0].clone()))
            .child(form::item(label("Password"), form::input(&self.password), None, self.errors[1].clone()))
            .child(
                div().flex().justify_end().child(
                    Button::new("submit-security")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child(if self.security_id.is_some() { "Update" } else { "Create" }),
                ),
            )
    }
}
