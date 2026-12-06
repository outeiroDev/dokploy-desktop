//! ≈ `components/dashboard/project/environment-variables.tsx`: variables comúns a
//! todos os servizos do ambiente (`environment.update { env }`), con Ctrl/Cmd+S.
//! Pendente (coma en `project_environment.rs`): `VaultImportDialog` e o autocompletado.

use dokploy_api::routers::environment::{self, UpdateEnvironment};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::projects::handle_project::OnSaved;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::{dialog, form, sonner};
use crate::globals::{color, radius};
use crate::utils::{api, session};

pub struct EnvironmentVariables {
    environment_id: String,
    env: Entity<EditorState>,
    can_write: bool,
    error: Option<SharedString>,
    submitting: bool,
    on_saved: OnSaved,
}

/// `permissions.environmentEnvVars.read`: sen el, Dokploy non pinta o disparador.
pub fn can_read(cx: &App) -> bool {
    session::session(cx).read(cx).permissions.can("environmentEnvVars", "read")
}

pub fn open(environment_id: String, on_saved: OnSaved, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| EnvironmentVariables::new(environment_id, on_saved, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            // `sm:max-w-6xl`
            .w(px(1152.))
            .title(dialog::header(
                "Environment Variables",
                Some("Update the environment variables that are accessible to all services in this environment.".into()),
            ))
            .child(view.clone())
    });
}

impl EnvironmentVariables {
    fn new(environment_id: String, on_saved: OnSaved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let can_write = session::session(cx).read(cx).permissions.can("environmentEnvVars", "write");
        let env = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("properties")
                .placeholder("NODE_ENV=development\nDATABASE_URL=postgresql://localhost:5432/mydb\nAPI_KEY=your-api-key-here")
        });
        let id = environment_id.clone();
        let request = api::call(cx, move |c| async move { environment::one(&c, &id).await });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(e) = request.await {
                this.update_in(cx, |this, window, cx| {
                    this.env.update(cx, |s, cx| s.set_value(e.env.unwrap_or_default(), window, cx));
                })
                .ok();
            }
        })
        .detach();
        Self {
            environment_id,
            env,
            can_write,
            error: None,
            submitting: false,
            on_saved,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.submitting || !self.can_write {
            return;
        }
        self.submitting = true;
        self.error = None;
        cx.notify();
        let input = UpdateEnvironment {
            environment_id: self.environment_id.clone(),
            env: Some(self.env.read(cx).value().to_string()),
            ..Default::default()
        };
        let request = api::call(cx, move |c| async move { environment::update(&c, &input).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.submitting = false;
                match result {
                    Ok(()) => {
                        sonner::success("Environment variables updated successfully", None, cx);
                        (this.on_saved)(window, cx);
                    }
                    Err(err) => {
                        this.error = Some(format!("{err:#}").into());
                        sonner::error("Error updating the environment variables", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for EnvironmentVariables {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .capture_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                let k = &e.keystroke;
                if k.key == "s" && (k.modifiers.control || k.modifiers.platform) {
                    cx.stop_propagation();
                    this.submit(window, cx);
                }
            }))
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(alert_block(
                AlertType::Info,
                div()
                    .child("Use this syntax to reference environment-level variables in your service environments: ")
                    .child(div().font_family("monospace").child("API_URL=${{environment.API_URL}}"))
                    .child(". You can also reference secrets from a configured vault provider: ")
                    .child(div().font_family("monospace").child("DB_URL=${{vault.<provider>.<secret>}}")),
            ))
            .child(form::label("Environment variables"))
            .child(
                // `h-140 font-mono`
                div()
                    .h(px(560.))
                    .rounded(radius::lg())
                    .border_1()
                    .border_color(color::input())
                    .overflow_hidden()
                    .font_family("monospace")
                    .child(Editor::new(&self.env).h_full().disabled(!self.can_write)),
            )
            .when(self.can_write, |el| {
                el.child(
                    div().flex().justify_end().child(
                        Button::new("update-environment-env")
                            .loading(self.submitting)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .child("Update"),
                    ),
                )
            })
    }
}
