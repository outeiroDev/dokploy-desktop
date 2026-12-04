//! ≈ `components/dashboard/projects/handle-project.tsx`: diálogo para crear ou
//! actualizar un proxecto (nome, descrición e etiquetas).

use std::rc::Rc;

use dokploy_api::routers::{project, tag};
use dokploy_api::schema::Tag;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::WindowExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::tag_selector::{Mode, TagSelect};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::color;
use crate::router::{self, Route};
use crate::utils::api;

pub type OnSaved = Rc<dyn Fn(&mut Window, &mut App)>;

/// `AddProjectSchema.name`: o mesmo que a validación de zod en Dokploy.
pub fn validate_name(raw: &str) -> Result<String, &'static str> {
    let name = raw.trim();
    if raw.is_empty() {
        return Err("Project name is required");
    }
    // `/^[\p{L}\p{N}_-][\p{L}\p{N}\s_.-]*[\p{L}\p{N}_-]$/u`
    let edge = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    let middle = |c: char| edge(c) || c.is_whitespace() || c == '.';
    let chars: Vec<char> = name.chars().collect();
    let valid = chars.len() >= 2
        && edge(chars[0])
        && edge(chars[chars.len() - 1])
        && chars[1..chars.len() - 1].iter().all(|&c| middle(c));
    if !valid {
        return Err(
            "Project name must start and end with a letter, number, hyphen or underscore. Spaces are allowed in between.",
        );
    }
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        return Err("Project name cannot start with a number");
    }
    Ok(name.to_string())
}

pub struct HandleProject {
    project_id: Option<String>,
    name: Entity<InputState>,
    description: Entity<TextareaState>,
    tags: Entity<TagSelect>,
    name_error: Option<&'static str>,
    error: Option<SharedString>,
    submitting: bool,
    on_saved: OnSaved,
}

/// Abre o diálogo. `project_id` = `None` crea; `Some` actualiza.
pub fn open(project_id: Option<String>, tags: Vec<Tag>, on_saved: OnSaved, window: &mut Window, cx: &mut App) {
    let editing = project_id.is_some();
    let view = cx.new(|cx| HandleProject::new(project_id, tags, on_saved, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(512.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(if editing { "Update project" } else { "Add a project" }),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child("The home of something big!"),
                    ),
            )
            .child(view.clone())
    });
}

impl HandleProject {
    fn new(project_id: Option<String>, tags: Vec<Tag>, on_saved: OnSaved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Vandelay Industries"));
        let description = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Description about your project...")
                .rows(3)
        });
        let tags = cx.new(|cx| TagSelect::new(Mode::Selector, "project-tags", tags, Vec::new(), window, cx));

        // Ao actualizar: `project.one` enche o formulario.
        if let Some(id) = project_id.clone() {
            let request = api::call(cx, move |c| async move { project::one(&c, &id).await });
            cx.spawn_in(window, async move |this, cx| {
                if let Ok(p) = request.await {
                    this.update_in(cx, |this, window, cx| {
                        this.name.update(cx, |s, cx| s.set_value(p.name.clone(), window, cx));
                        this.description.update(cx, |s, cx| {
                            s.set_value(p.description.clone().unwrap_or_default(), window, cx)
                        });
                        let selected = p.project_tags.iter().filter_map(|t| t.tag_id().map(str::to_string)).collect();
                        this.tags.update(cx, |t, cx| t.set_selected(selected, cx));
                    })
                    .ok();
                }
            })
            .detach();
        }

        Self {
            project_id,
            name,
            description,
            tags,
            name_error: None,
            error: None,
            submitting: false,
            on_saved,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.submitting {
            return;
        }
        let name = match validate_name(&self.name.read(cx).value()) {
            Ok(name) => name,
            Err(msg) => {
                self.name_error = Some(msg);
                cx.notify();
                return;
            }
        };
        self.name_error = None;
        self.error = None;
        self.submitting = true;
        cx.notify();

        let description = self.description.read(cx).value().to_string();
        let tag_ids = self.tags.read(cx).selected(cx);
        let project_id = self.project_id.clone();

        let request = api::call(cx, move |c| async move {
            // `{ projectId, environmentId }` do proxecto creado/actualizado.
            let (id, env) = match project_id {
                Some(id) => {
                    project::update(
                        &c,
                        &project::UpdateProject {
                            project_id: id.clone(),
                            name: Some(name),
                            description: Some(description),
                            env: None,
                        },
                    )
                    .await?;
                    (id, None)
                }
                None => {
                    let created = project::create(
                        &c,
                        &project::CreateProject {
                            name,
                            description: Some(description),
                        },
                    )
                    .await?;
                    (created.project.project_id, created.environment.map(|e| e.environment_id))
                }
            };
            // Un fallo nas etiquetas non desfai o proxecto: Dokploy só avisa.
            let tags_ok = tag::bulk_assign(&c, &id, &tag_ids).await.is_ok();
            Ok((id, env, tags_ok))
        });

        let editing = self.project_id.is_some();
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.submitting = false;
                match result {
                    Ok((project_id, environment_id, tags_ok)) => {
                        if !tags_ok {
                            sonner::error("Failed to assign tags to project", cx);
                        }
                        (this.on_saved)(window, cx);
                        sonner::success(if editing { "Project Updated" } else { "Project Created" }, None, cx);
                        window.close_dialog(cx);
                        if let Some(environment_id) = environment_id {
                            router::navigate(Route::Environment { project_id, environment_id }, window, cx);
                        }
                    }
                    Err(err) => {
                        this.error = Some(format!("{err:#}").into());
                        sonner::error(
                            if editing { "Error updating a project" } else { "Error creating a project" },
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

/// `FormLabel`: `text-sm font-medium`.
pub fn form_label(text: &'static str) -> Div {
    div().text_sm().font_weight(FontWeight::MEDIUM).child(text)
}

/// `FormMessage`: `text-sm text-destructive`.
pub fn form_message(text: &'static str) -> Div {
    div().text_sm().text_color(color::destructive()).child(text)
}

impl Render for HandleProject {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editing = self.project_id.is_some();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(form_label("Name"))
                    .child(Input::new(&self.name).h_10())
                    .when_some(self.name_error, |el, e| el.child(form_message(e))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(form_label("Description"))
                    .child(Textarea::new(&self.description).min_h(px(80.))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(form_label("Tags"))
                    .child(self.tags.clone()),
            )
            // DialogFooter
            .child(
                div().flex().justify_end().pt_2().child(
                    Button::new("submit-project")
                        .variant(Variant::Default)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .when(self.submitting, |b| b.child(icon(Lucide::LoaderCircle)))
                        .child(if editing { "Update" } else { "Create" }),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::validate_name;

    #[test]
    fn same_rules_as_dokploy() {
        assert_eq!(validate_name("  My App  "), Ok("My App".into()));
        assert_eq!(validate_name("a_b-c.d"), Ok("a_b-c.d".into()));
        assert!(validate_name("").is_err());
        assert!(validate_name("x").is_err());
        assert!(validate_name("1app").is_err());
        assert!(validate_name("app.").is_err());
        assert!(validate_name("ap/p").is_err());
    }
}
