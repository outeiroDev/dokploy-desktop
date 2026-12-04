//! ≈ `components/dashboard/projects/project-environment.tsx`: variables de entorno
//! comúns a todos os servizos do proxecto (`project.update { env }`), con Ctrl/Cmd+S.
//! Pendente: `VaultImportDialog` e o autocompletado de variables.

use dokploy_api::routers::project;
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::component::WindowExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::projects::handle_project::{OnSaved, form_label};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::{api, session};

pub struct ProjectEnvironment {
    project_id: String,
    env: Entity<EditorState>,
    can_write: bool,
    error: Option<SharedString>,
    submitting: bool,
    on_saved: OnSaved,
}

pub fn open(project_id: String, on_saved: OnSaved, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| ProjectEnvironment::new(project_id, on_saved, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            // `sm:max-w-6xl`
            .w(px(1152.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Project Environment"))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child("Update the env Environment variables that are accessible to all services of this project."),
                    ),
            )
            .child(view.clone())
    });
}

impl ProjectEnvironment {
    fn new(project_id: String, on_saved: OnSaved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let can_write = session::session(cx).read(cx).permissions.can("projectEnvVars", "write");
        let env = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("properties")
                .placeholder("NODE_ENV=production\nPORT=3000")
        });
        let id = project_id.clone();
        let request = api::call(cx, move |c| async move { project::one(&c, &id).await });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(p) = request.await {
                this.update_in(cx, |this, window, cx| {
                    this.env.update(cx, |s, cx| s.set_value(p.env.unwrap_or_default(), window, cx));
                })
                .ok();
            }
        })
        .detach();
        Self {
            project_id,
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
        let input = project::UpdateProject {
            project_id: self.project_id.clone(),
            env: Some(self.env.read(cx).value().to_string()),
            ..Default::default()
        };
        let request = api::call(cx, move |c| async move { project::update(&c, &input).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.submitting = false;
                match result {
                    Ok(()) => {
                        sonner::success("Project env updated successfully", None, cx);
                        (this.on_saved)(window, cx);
                    }
                    Err(err) => {
                        this.error = Some(format!("{err:#}").into());
                        sonner::error("Error updating the env", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ProjectEnvironment {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            // Ctrl/Cmd+S garda, coma en Dokploy.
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
                    .child("Use this syntax to reference project-level variables in your service environments: ")
                    .child(div().font_family("monospace").child("DATABASE_URL=${{project.DATABASE_URL}}")),
            ))
            .child(form_label("Environment variables"))
            .child(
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
                        Button::new("update-env")
                            .variant(Variant::Default)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .when(self.submitting, |b| b.child(icon(Lucide::LoaderCircle)))
                            .child("Update"),
                    ),
                )
            })
    }
}
