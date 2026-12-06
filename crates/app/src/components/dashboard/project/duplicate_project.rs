//! ≈ `components/dashboard/project/duplicate-project.tsx`: diálogo "Duplicate Services"
//! (a un proxecto novo ou a un ambiente existente).

use dokploy_api::routers::project::{self, DuplicateProject, DuplicateService};
use dokploy_api::routers::environment;
use dokploy_api::schema::Project;
use dokploy_api::schema::environment::EnvService;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::projects::handle_project::OnSaved;
use crate::components::dashboard::shared::form_select::{FormSelect, FormSelectEvent, SelectOption};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{dialog, form, sonner};
use crate::globals::{color, radius};
use crate::router::{self, Route};
use crate::utils::api;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    NewProject,
    ExistingEnvironment,
}

pub struct Duplicate {
    environment_id: String,
    services: Vec<EnvService>,
    target: Target,
    name: Entity<InputState>,
    description: Entity<InputState>,
    projects: Vec<Project>,
    project: Entity<FormSelect>,
    environment: Entity<FormSelect>,
    pending: bool,
    on_done: OnSaved,
    _subs: Vec<Subscription>,
}

/// Abre o diálogo cos servizos seleccionados (`services` filtrados por `selected_ids`).
pub fn open(
    environment_id: String,
    services: Vec<EnvService>,
    selected_ids: Vec<String>,
    on_done: OnSaved,
    window: &mut Window,
    cx: &mut App,
) {
    let services: Vec<EnvService> = services.into_iter().filter(|s| selected_ids.contains(&s.id)).collect();
    let view = cx.new(|cx| Duplicate::new(environment_id, services, on_done, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(512.))
            .title(dialog::header(
                "Duplicate Services",
                Some("Choose where to duplicate the selected services".into()),
            ))
            .child(view.clone())
    });
}

impl Duplicate {
    fn new(environment_id: String, services: Vec<EnvService>, on_done: OnSaved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("New project name"));
        let description = cx.new(|cx| InputState::new(window, cx).placeholder("Project description (optional)"));
        let project = cx.new(|_| FormSelect::new("Select target project"));
        let environment = cx.new(|_| FormSelect::new("Select target environment"));
        let subs = vec![
            cx.subscribe(&name, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.subscribe(&project, |this, select, _: &FormSelectEvent, cx| {
                let project_id = select.read(cx).value().to_string();
                this.environment.update(cx, |s, cx| {
                    s.set_value("", cx);
                    s.set_options(Vec::new(), cx);
                });
                let request = api::call(cx, move |c| async move { environment::by_project_id(&c, &project_id).await });
                cx.spawn(async move |this, cx| {
                    if let Ok(envs) = request.await {
                        this.update(cx, |this, cx| {
                            let options = envs
                                .iter()
                                .map(|e| SelectOption::new(e.environment_id.clone(), e.name.clone()))
                                .collect();
                            this.environment.update(cx, |s, cx| s.set_options(options, cx));
                        })
                        .ok();
                    }
                })
                .detach();
                cx.notify();
            }),
            cx.subscribe(&environment, |_, _, _: &FormSelectEvent, cx| cx.notify()),
        ];
        let request = api::call(cx, |c| async move { project::all(&c).await });
        cx.spawn(async move |this, cx| {
            if let Ok(projects) = request.await {
                this.update(cx, |this, cx| {
                    // `allProjects.filter((p) => p.projectId !== environmentId)` (sic)
                    let options = projects
                        .iter()
                        .filter(|p| p.project_id != this.environment_id)
                        .map(|p| SelectOption::new(p.project_id.clone(), p.name.clone()))
                        .collect();
                    this.project.update(cx, |s, cx| s.set_options(options, cx));
                    this.projects = projects;
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
        Self {
            environment_id,
            services,
            target: Target::NewProject,
            name,
            description,
            projects: Vec::new(),
            project,
            environment,
            pending: false,
            on_done,
            _subs: subs,
        }
    }

    fn set_target(&mut self, target: Target, cx: &mut Context<Self>) {
        self.target = target;
        if target != Target::ExistingEnvironment {
            self.project.update(cx, |s, cx| s.set_value("", cx));
            self.environment.update(cx, |s, cx| s.set_value("", cx));
        }
        cx.notify();
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().to_string();
        let target_project = self.project.read(cx).value().to_string();
        let target_env = self.environment.read(cx).value().to_string();
        if self.target == Target::NewProject && name.is_empty() {
            sonner::error("Project name is required", cx);
            return;
        }
        if self.target == Target::ExistingEnvironment {
            if target_project.is_empty() {
                sonner::error("Please select a target project", cx);
                return;
            }
            if target_env.is_empty() {
                sonner::error("Please select a target environment", cx);
                return;
            }
        }
        let input = DuplicateProject {
            source_environment_id: target_env,
            name,
            description: self.description.read(cx).value().to_string(),
            include_services: true,
            selected_services: self
                .services
                .iter()
                .map(|s| DuplicateService {
                    id: s.id.clone(),
                    kind: s.kind.router().to_string(),
                })
                .collect(),
            duplicate_in_same_project: self.target == Target::ExistingEnvironment,
        };
        let new_project = self.target == Target::NewProject;
        self.pending = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { project::duplicate(&c, &input).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(created) => {
                        sonner::success(
                            if new_project {
                                "Project duplicated successfully"
                            } else {
                                "Services duplicated successfully"
                            },
                            None,
                            cx,
                        );
                        window.close_dialog(cx);
                        (this.on_done)(window, cx);
                        if new_project
                            && let (Some(project_id), Some(environment_id)) = (created.project_id, created.environment_id)
                        {
                            router::navigate(Route::Environment { project_id, environment_id }, window, cx);
                        }
                    }
                    Err(err) => {
                        sonner::error(api::error_message(&err), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `RadioGroupItem` + `Label`.
    fn radio(&self, id: &'static str, label: &'static str, value: Target, cx: &mut Context<Self>) -> Stateful<Div> {
        let checked = self.target == value;
        div()
            .id(id)
            .flex()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.set_target(value, cx)))
            .child(
                div()
                    .size_4()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .border_1()
                    .border_color(if checked { color::primary() } else { color::input() })
                    .when(checked, |el| el.child(div().size_2().rounded_full().bg(color::primary()))),
            )
            .child(form::label(label))
    }
}

impl Render for Duplicate {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name_empty = self.name.read(cx).value().is_empty();
        let target_project = self.project.read(cx).value().to_string();
        let target_env = self.environment.read(cx).value().to_string();
        let no_projects = self.projects.iter().all(|p| p.project_id == self.environment_id);
        let disabled = self.pending
            || (self.target == Target::NewProject && name_empty)
            || (self.target == Target::ExistingEnvironment && (target_project.is_empty() || target_env.is_empty()));
        let label = match (self.pending, self.target) {
            (true, Target::NewProject) => "Duplicating to new project...",
            (true, Target::ExistingEnvironment) => "Duplicating to environment...",
            (false, Target::NewProject) => "Duplicate to new project",
            (false, Target::ExistingEnvironment) => "Duplicate to environment",
        };
        let radios = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.radio("duplicate-new-project", "New project", Target::NewProject, cx))
            .child(self.radio(
                "duplicate-existing-environment",
                "Existing environment",
                Target::ExistingEnvironment,
                cx,
            ));
        div()
            .flex()
            .flex_col()
            .gap_4()
            .py_4()
            .child(form::field(form::label("Duplicate to"), radios, None, None))
            .when(self.target == Target::NewProject, |el| {
                el.child(form::field(form::label("Name"), Input::new(&self.name).h_10(), None, None)).child(form::field(
                    form::label("Description"),
                    Input::new(&self.description).h_10(),
                    None,
                    None,
                ))
            })
            .when(self.target == Target::ExistingEnvironment, |el| {
                if no_projects {
                    el.child(
                        div()
                            .py_4()
                            .text_center()
                            .text_sm()
                            .text_color(color::muted_foreground())
                            .child("No other projects available. Create a new project first."),
                    )
                } else {
                    el.child(form::field(form::label("Target Project"), self.project.clone(), None, None))
                        .when(!target_project.is_empty(), |el| {
                            el.child(form::field(form::label("Target Environment"), self.environment.clone(), None, None))
                        })
                }
            })
            .child(form::field(
                form::label("Selected services to duplicate"),
                div()
                    .id("duplicate-services")
                    .flex()
                    .flex_col()
                    .gap_2()
                    .max_h(px(200.))
                    .overflow_y_scroll()
                    .p_4()
                    .border_1()
                    .border_color(color::border())
                    .rounded(radius::md())
                    .children(
                        self.services
                            .iter()
                            .map(|s| div().text_sm().child(format!("{} ({})", s.name, s.kind.router()))),
                    ),
                None,
                None,
            ))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("cancel-duplicate")
                            .variant(Variant::Outline)
                            .disabled(self.pending)
                            .on_click(|_, window, cx| window.close_dialog(cx))
                            .child("Cancel"),
                    )
                    .child(
                        Button::new("confirm-duplicate")
                            .disabled(disabled)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .when(self.pending, |b| b.child(icon(Lucide::LoaderCircle)))
                            .child(label),
                    ),
            )
    }
}
