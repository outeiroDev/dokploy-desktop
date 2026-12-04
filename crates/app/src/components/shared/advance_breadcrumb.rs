//! ≈ `components/shared/advance-breadcrumb.tsx`: cabeceira das páxinas de proxecto
//! con selectores (popover + buscador) de proxecto, ambiente e servizo.
//!
//! Uso dende unha páxina:
//! ```ignore
//! let breadcrumb = advance_breadcrumb::view(&route, window, cx);   // Entity<AdvanceBreadcrumb>
//! div().child(breadcrumb.clone())
//! ```
//! Funciona con `Route::Environment` e `Route::Service` (o selector de servizo só
//! aparece neste último). Despois de crear/borrar servizos ou ambientes, `reload(cx)`.

use dokploy_api::routers::{environment, project};
use dokploy_api::schema::environment::EnvironmentOne;
use dokploy_api::schema::{Environment, Project, ServiceKind};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::popover::Popover;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::project::service_icon::service_type_icon;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::separator;
use crate::globals::{color, radius};
use crate::router::{self, Route};
use crate::utils::api;

pub struct AdvanceBreadcrumb {
    project_id: Option<String>,
    environment_id: Option<String>,
    service_id: Option<String>,
    /// `api.project.all`
    projects: Vec<Project>,
    /// `api.environment.one`
    environment: Option<EnvironmentOne>,
    /// `api.environment.byProjectId`
    environments: Option<Vec<EnvironmentOne>>,
    expanded_project: Option<String>,
    project_search: Entity<InputState>,
    environment_search: Entity<InputState>,
    service_search: Entity<InputState>,
    _subs: Vec<Subscription>,
}

/// Crea a cabeceira para a ruta actual (`Route::Environment` ou `Route::Service`).
pub fn view(route: &Route, window: &mut Window, cx: &mut App) -> Entity<AdvanceBreadcrumb> {
    let route = route.clone();
    cx.new(|cx| AdvanceBreadcrumb::from_route(&route, window, cx))
}

impl AdvanceBreadcrumb {
    pub fn from_route(route: &Route, window: &mut Window, cx: &mut Context<Self>) -> Self {
        match route {
            Route::Environment {
                project_id,
                environment_id,
            } => Self::new(Some(project_id.clone()), Some(environment_id.clone()), None, window, cx),
            Route::Service {
                project_id,
                environment_id,
                service_id,
                ..
            } => Self::new(
                Some(project_id.clone()),
                Some(environment_id.clone()),
                Some(service_id.clone()),
                window,
                cx,
            ),
            _ => Self::new(None, None, None, window, cx),
        }
    }

    pub fn new(
        project_id: Option<String>,
        environment_id: Option<String>,
        service_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = |placeholder: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let project_search = search("Find Project...", window, cx);
        let environment_search = search("Find Environment...", window, cx);
        let service_search = search("Find Service...", window, cx);
        let mut subs = Vec::new();
        for input in [&project_search, &environment_search, &service_search] {
            subs.push(cx.subscribe(input, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }));
        }
        let mut this = Self {
            project_id,
            environment_id,
            service_id,
            projects: Vec::new(),
            environment: None,
            environments: None,
            expanded_project: None,
            project_search,
            environment_search,
            service_search,
            _subs: subs,
        };
        this.reload(cx);
        this
    }

    /// Volve pedir proxectos, ambiente e ambientes do proxecto (`invalidate`).
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let projects = api::call(cx, |c| async move { project::all(&c).await });
        let env_id = self.environment_id.clone();
        let environment = api::call(cx, move |c| async move {
            match env_id {
                Some(id) => environment::one(&c, &id).await.map(Some),
                None => Ok(None),
            }
        });
        let project_id = self.project_id.clone();
        let environments = api::call(cx, move |c| async move {
            match project_id {
                Some(id) => environment::by_project_id(&c, &id).await.map(Some),
                None => Ok(None),
            }
        });
        cx.spawn(async move |this, cx| {
            let (projects, environment, environments) = (projects.await, environment.await, environments.await);
            this.update(cx, |this, cx| {
                if let Ok(p) = projects {
                    this.projects = p;
                }
                if let Ok(e) = environment {
                    this.environment = e;
                }
                if let Ok(e) = environments {
                    this.environments = e;
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn current_project(&self) -> Option<&Project> {
        let id = self.project_id.as_deref()?;
        self.projects.iter().find(|p| p.project_id == id)
    }
}

/// Orde de `extractServicesFromEnvironment` neste compoñente.
const SERVICE_ORDER: [ServiceKind; 8] = [
    ServiceKind::Application,
    ServiceKind::Compose,
    ServiceKind::Postgres,
    ServiceKind::Mysql,
    ServiceKind::Mariadb,
    ServiceKind::Redis,
    ServiceKind::Mongo,
    ServiceKind::Libsql,
];

/// `matchesSearch`
fn matches(search: &str, values: &[Option<&str>]) -> bool {
    let term = search.trim().to_lowercase();
    term.is_empty() || values.iter().flatten().any(|v| v.to_lowercase().contains(&term))
}

/// `getTargetEnvironmentId`: o elixido, ou `production`, ou o primeiro.
fn target_environment(project: &Project, selected: Option<&str>) -> Option<String> {
    selected.map(str::to_string).or_else(|| {
        project
            .environments
            .iter()
            .find(|e| e.name == "production")
            .or(project.environments.first())
            .map(|e| e.environment_id.clone())
    })
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

/// Botón disparador (`variant="ghost" h-auto px-2 py-1.5 gap-2`).
fn trigger(id: &'static str) -> Button {
    Button::new(id)
        .variant(Variant::Ghost)
        .h_auto()
        .px_2()
        .py_1p5()
        .gap_2()
}

/// `CommandInput` co `kbd` "Esc" á dereita.
fn command_input(state: &Entity<InputState>) -> Div {
    div()
        .relative()
        .flex()
        .items_center()
        .gap_2()
        .px_3()
        .border_b_1()
        .border_color(color::border())
        .child(icon(Lucide::Search).text_color(color::muted_foreground()).opacity(0.5))
        .child(Input::new(state).appearance(false).h_10().text_sm().pr_10())
        .child(
            div()
                .absolute()
                .right_2()
                .top_0()
                .bottom_0()
                .flex()
                .items_center()
                .child(
                    div()
                        .h_5()
                        .flex()
                        .items_center()
                        .px_1p5()
                        .rounded(radius::sm())
                        .border_1()
                        .border_color(color::border())
                        .bg(color::muted())
                        .font_family("monospace")
                        .text_size(px(10.))
                        .font_weight(FontWeight::MEDIUM)
                        .child("Esc"),
                ),
        )
}

/// `CommandItem`
fn command_item(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .justify_between()
        .px_2()
        .rounded(radius::sm())
        .text_sm()
        .cursor_pointer()
        .hover(|s| s.bg(color::secondary()))
}

/// `CommandEmpty`
fn command_empty(text: &'static str) -> Div {
    div().py_6().text_center().text_sm().child(text)
}

fn check(size: Pixels) -> impl IntoElement {
    icon(Lucide::Check).size(size).text_color(color::primary())
}

impl AdvanceBreadcrumb {
    fn project_popover(&self, cx: &mut Context<Self>) -> Popover {
        let name = self.current_project().map(|p| p.name.clone());
        let this = cx.entity().downgrade();
        let search = self.project_search.clone();
        Popover::new("project-selector")
            .anchor(Anchor::TopLeft)
            .trigger(
                trigger("project-trigger")
                    .child(icon(Lucide::FolderInput).text_color(color::muted_foreground()))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .max_w(px(150.))
                            .truncate()
                            .child(name.unwrap_or_else(|| "Select Project".into())),
                    )
                    .child(icon(Lucide::ChevronDown).text_color(color::muted_foreground())),
            )
            .p_0()
            .w(px(380.))
            .content(move |state, _, cx| {
                let Some(this) = this.upgrade() else { return div() };
                let popover = cx.entity();
                let bc = this.read(cx);
                let query = search.read(cx).value().to_string();
                let projects: Vec<Project> = bc
                    .projects
                    .iter()
                    .filter(|p| matches(&query, &[Some(&p.name), p.description.as_deref()]))
                    .cloned()
                    .collect();
                let (current_project, current_env, expanded) =
                    (bc.project_id.clone(), bc.environment_id.clone(), bc.expanded_project.clone());
                let _ = state;

                let mut rows: Vec<AnyElement> = Vec::new();
                for (i, p) in projects.iter().enumerate() {
                    let total = p.total_services();
                    let envs = p.environments.len();
                    let is_selected = current_project.as_deref() == Some(p.project_id.as_str());
                    let is_expanded = expanded.as_deref() == Some(p.project_id.as_str());
                    let (project, this2, popover2) = (p.clone(), this.clone(), popover.clone());
                    rows.push(
                        command_item(("project", i))
                            .py_3()
                            .on_click(move |_, window, cx| {
                                if project.environments.len() > 1 {
                                    let id = project.project_id.clone();
                                    this2.update(cx, |bc, cx| {
                                        bc.expanded_project = if is_expanded { None } else { Some(id) };
                                        cx.notify();
                                    });
                                } else {
                                    select_project(&this2, &popover2, &project, None, window, cx);
                                }
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .size_8()
                                            .rounded(radius::md())
                                            .bg(color::muted())
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(p.name.chars().take(2).collect::<String>().to_uppercase()),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(div().font_weight(FontWeight::MEDIUM).child(p.name.clone()))
                                            .child(
                                                div().text_color(color::muted_foreground()).child(format!(
                                                    "{} · {}",
                                                    plural(envs, "env"),
                                                    plural(total, "service")
                                                )),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .when(is_selected, |el| el.child(check(px(16.))))
                                    .when(envs > 1, |el| {
                                        el.child(
                                            icon(Lucide::ChevronRight)
                                                .text_color(color::muted_foreground())
                                                .when(is_expanded, |i| i.rotate(percentage(0.25))),
                                        )
                                    }),
                            )
                            .into_any_element(),
                    );
                    if is_expanded {
                        let envs = p.environments.iter().enumerate().map(|(j, env): (usize, &Environment)| {
                            let (project, this3, popover3) = (p.clone(), this.clone(), popover.clone());
                            let env_id = env.environment_id.clone();
                            let is_env_selected = current_env.as_deref() == Some(env.environment_id.as_str());
                            command_item(("project-env", i * 1000 + j))
                                .py_2()
                                .on_click(move |_, window, cx| {
                                    select_project(&this3, &popover3, &project, Some(&env_id), window, cx)
                                })
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(div().text_xs().child(env.name.clone()))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(color::muted_foreground())
                                                .child(plural(env.services.len(), "service")),
                                        ),
                                )
                                .when(is_env_selected, |el| el.child(check(px(12.))))
                        });
                        rows.push(
                            div()
                                .ml_11()
                                .pl_3()
                                .py_1()
                                .border_l_1()
                                .border_color(color::border())
                                .flex()
                                .flex_col()
                                .gap_1()
                                .children(envs)
                                .into_any_element(),
                        );
                    }
                }

                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .child(command_input(&search))
                    .child(
                        div()
                            .id("projects-list")
                            .h(px(300.))
                            .overflow_y_scroll()
                            .p_1()
                            .when(projects.is_empty(), |el| el.child(command_empty("No projects found.")))
                            .children(rows),
                    )
            })
    }

    fn environment_popover(&self, cx: &mut Context<Self>) -> Popover {
        let name = self.environment.as_ref().map(|e| e.name.clone());
        let this = cx.entity().downgrade();
        let search = self.environment_search.clone();
        Popover::new("environment-selector")
            .anchor(Anchor::TopLeft)
            .trigger(
                trigger("environment-trigger")
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .max_w(px(150.))
                            .truncate()
                            .child(name.unwrap_or_else(|| "production".into())),
                    )
                    .child(icon(Lucide::ChevronDown).text_color(color::muted_foreground())),
            )
            .p_0()
            .w(px(350.))
            .content(move |_, _, cx| {
                let Some(this) = this.upgrade() else { return div() };
                let popover = cx.entity();
                let bc = this.read(cx);
                let query = search.read(cx).value().to_string();
                let project_id = bc.project_id.clone().unwrap_or_default();
                let current = bc.environment_id.clone();
                let envs: Vec<(String, String)> = bc
                    .environments
                    .iter()
                    .flatten()
                    .filter(|e| matches(&query, &[Some(&e.name)]))
                    .map(|e| (e.environment_id.clone(), e.name.clone()))
                    .collect();
                let empty = envs.is_empty();
                let rows = envs.into_iter().enumerate().map(|(i, (id, name))| {
                    let is_selected = current.as_deref() == Some(id.as_str());
                    let route = Route::Environment {
                        project_id: project_id.clone(),
                        environment_id: id,
                    };
                    let popover = popover.clone();
                    command_item(("environment", i))
                        .py_2()
                        .on_click(move |_, window, cx| {
                            popover.update(cx, |s, cx| s.dismiss(window, cx));
                            router::navigate(route.clone(), window, cx);
                        })
                        .child(div().font_weight(FontWeight::MEDIUM).child(name))
                        .when(is_selected, |el| el.child(check(px(16.))))
                });
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .child(command_input(&search))
                    .child(
                        div()
                            .id("environments-list")
                            .h(px(300.))
                            .overflow_y_scroll()
                            .p_1()
                            .when(empty, |el| el.child(command_empty("No environments found.")))
                            .children(rows),
                    )
            })
    }

    fn service_popover(&self, kind: ServiceKind, name: String, custom_icon: Option<String>, cx: &mut Context<Self>) -> Popover {
        let this = cx.entity().downgrade();
        let search = self.service_search.clone();
        Popover::new("service-selector")
            .anchor(Anchor::TopLeft)
            .trigger(
                trigger("service-trigger")
                    .child(service_type_icon(kind, custom_icon.as_deref(), px(16.)))
                    .child(div().font_weight(FontWeight::MEDIUM).max_w(px(150.)).truncate().child(name))
                    .child(icon(Lucide::ChevronDown).text_color(color::muted_foreground())),
            )
            .p_0()
            .w(px(350.))
            .content(move |_, _, cx| {
                let Some(this) = this.upgrade() else { return div() };
                let popover = cx.entity();
                let bc = this.read(cx);
                let query = search.read(cx).value().to_string();
                let (project_id, environment_id, current) = (
                    bc.project_id.clone().unwrap_or_default(),
                    bc.environment_id.clone().unwrap_or_default(),
                    bc.service_id.clone(),
                );
                // `extractServicesFromEnvironment` do breadcrumb: por tipo, sen ordenar.
                let mut services: Vec<_> = bc
                    .environment
                    .iter()
                    .flat_map(|e| e.services.iter())
                    .filter(|s| matches(&query, &[Some(&s.name)]))
                    .cloned()
                    .collect();
                services.sort_by_key(|s| SERVICE_ORDER.iter().position(|k| *k == s.kind));
                let empty = services.is_empty();
                let rows = services.into_iter().enumerate().map(|(i, s)| {
                    let is_selected = current.as_deref() == Some(s.id.as_str());
                    let route = Route::Service {
                        project_id: project_id.clone(),
                        environment_id: environment_id.clone(),
                        kind: s.kind,
                        service_id: s.id.clone(),
                        tab: None,
                    };
                    let popover = popover.clone();
                    command_item(("service", i))
                        .py_2()
                        .on_click(move |_, window, cx| {
                            popover.update(cx, |st, cx| st.dismiss(window, cx));
                            router::navigate(route.clone(), window, cx);
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .size_8()
                                        .rounded(radius::md())
                                        .bg(color::muted())
                                        .child(service_type_icon(s.kind, s.icon.as_deref(), px(16.))),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(div().font_weight(FontWeight::MEDIUM).child(s.name.clone()))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(color::muted_foreground())
                                                .child(capitalize(s.kind.router())),
                                        ),
                                ),
                        )
                        .when(is_selected, |el| el.child(check(px(16.))))
                });
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .child(command_input(&search))
                    .child(
                        div()
                            .id("services-list")
                            .h(px(300.))
                            .overflow_y_scroll()
                            .p_1()
                            .when(empty, |el| el.child(command_empty("No services found.")))
                            .children(rows),
                    )
            })
    }
}

/// `handleProjectSelect`: navega ao ambiente elixido (ou ao por defecto) do proxecto.
fn select_project(
    this: &Entity<AdvanceBreadcrumb>,
    popover: &Entity<gpui_kit::component::popover::PopoverState>,
    project: &Project,
    environment_id: Option<&str>,
    window: &mut Window,
    cx: &mut App,
) {
    if let Some(environment_id) = target_environment(project, environment_id) {
        router::navigate(
            Route::Environment {
                project_id: project.project_id.clone(),
                environment_id,
            },
            window,
            cx,
        );
    }
    this.update(cx, |bc, cx| {
        bc.expanded_project = None;
        cx.notify();
    });
    popover.update(cx, |s, cx| s.dismiss(window, cx));
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

impl Render for AdvanceBreadcrumb {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let collapsed = router::sidebar_collapsed(cx);
        let sidebar_trigger = div().ml(px(-4.)).child(
            Button::new("sidebar-trigger")
                .variant(Variant::Ghost)
                .size(Size::IconXs)
                .on_click(|_, _, cx| router::toggle_sidebar(cx))
                .child(icon(Lucide::PanelLeft)),
        );
        let header = div()
            .flex()
            .flex_shrink_0()
            .min_w_0()
            .items_center()
            .gap_2()
            .when(collapsed, |el| el.h_12())
            .when(!collapsed, |el| el.h_16());

        // Só na páxina de proxectos (sen `projectId`).
        if self.project_id.is_none() {
            return header.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(sidebar_trigger)
                    .child(separator::vertical().h_4().mr_2())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(icon(Lucide::FolderInput).text_color(color::muted_foreground()))
                            .child(div().font_weight(FontWeight::MEDIUM).child("Projects")),
                    ),
            );
        }

        let env_count = self.environments.as_ref().map(Vec::len);
        let env_name = self.environment.as_ref().map(|e| e.name.clone());
        let current_service = self
            .service_id
            .as_deref()
            .and_then(|id| self.environment.as_ref()?.service(id).cloned());

        let mut selectors = div().flex().items_center().min_w_0().child(self.project_popover(cx));
        match env_count {
            Some(n) if n > 1 => selectors = selectors.child(self.environment_popover(cx)),
            Some(1) => {
                selectors = selectors.child(
                    div()
                        .ml_1()
                        .flex_shrink_0()
                        .max_w(px(150.))
                        .truncate()
                        .text_sm()
                        .child(env_name.unwrap_or_else(|| "production".into())),
                )
            }
            _ => {}
        }
        if let (Some(service), Some(project_id), Some(environment_id)) =
            (current_service, self.project_id.clone(), self.environment_id.clone())
        {
            selectors = selectors
                .child(separator::vertical().mx_2().h_6())
                .child(self.service_popover(service.kind, service.name.clone(), service.icon.clone(), cx))
                .child(
                    Button::new("close-service")
                        .variant(Variant::Ghost)
                        .size(Size::IconXs)
                        .ml_1()
                        .on_click(move |_, window, cx| {
                            router::navigate(
                                Route::Environment {
                                    project_id: project_id.clone(),
                                    environment_id: environment_id.clone(),
                                },
                                window,
                                cx,
                            )
                        })
                        .child(icon(Lucide::X).text_color(color::muted_foreground())),
                );
        }

        header.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .min_w_0()
                .w_full()
                .child(sidebar_trigger)
                .child(separator::vertical().h_4().mr_2())
                .child(selectors),
        )
    }
}
