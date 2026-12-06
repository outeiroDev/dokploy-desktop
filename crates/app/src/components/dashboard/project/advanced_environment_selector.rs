//! ≈ `components/dashboard/project/advanced-environment-selector.tsx`: "/ <ambiente> ⌄"
//! na cabeceira do ambiente, cos ambientes do proxecto e os diálogos de crear,
//! editar e borrar ambientes.

use dokploy_api::routers::environment::{self, CreateEnvironment, UpdateEnvironment};
use dokploy_api::schema::ServiceKind;
use dokploy_api::schema::environment::EnvironmentOne;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::projects::handle_project::OnSaved;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::dropdown_menu::{self as menu, Entry};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{dialog, dropdown_menu, form, sonner};
use crate::globals::{color, radius};
use crate::router::{self, Route};
use crate::utils::{api, session};

pub struct AdvancedEnvironmentSelector {
    project_id: String,
    current_environment_id: String,
    environments: Vec<EnvironmentOne>,
    /// Avísase á páxina tras crear/editar/borrar (refresca ambiente e migas).
    on_changed: OnSaved,
}

/// `servicesCount` / `haveServices` de Dokploy (non contan libsql).
fn services_count(env: &EnvironmentOne) -> usize {
    env.services.iter().filter(|s| s.kind != ServiceKind::Libsql).count()
}

impl AdvancedEnvironmentSelector {
    pub fn new(project_id: String, current_environment_id: String, on_changed: OnSaved, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            project_id,
            current_environment_id,
            environments: Vec::new(),
            on_changed,
        };
        this.reload(cx);
        this
    }

    /// `utils.environment.byProjectId.invalidate()`
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let project_id = self.project_id.clone();
        let request = api::call(cx, move |c| async move { environment::by_project_id(&c, &project_id).await });
        cx.spawn(async move |this, cx| {
            if let Ok(envs) = request.await {
                this.update(cx, |this, cx| {
                    this.environments = envs;
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn changed(&self, cx: &mut Context<Self>) -> OnSaved {
        let this = cx.entity().downgrade();
        let on_changed = self.on_changed.clone();
        std::rc::Rc::new(move |window, cx| {
            this.update(cx, |this, cx| this.reload(cx)).ok();
            on_changed(window, cx);
        })
    }
}

impl Render for AdvancedEnvironmentSelector {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self
            .environments
            .iter()
            .find(|e| e.environment_id == self.current_environment_id)
            .map(|e| e.name.clone());
        let permissions = &session::session(cx).read(cx).permissions;
        let (can_create, can_delete) = (
            permissions.can("environment", "create"),
            permissions.can("environment", "delete"),
        );

        let trigger = Button::new("environment-selector")
            .variant(Variant::Ghost)
            .h_auto()
            .p_2()
            .font_weight(FontWeight::NORMAL)
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap_1()
                    .child(div().text_color(color::muted_foreground()).child("/"))
                    .child(div().truncate().child(current.unwrap_or_else(|| "Select Environment".into())))
                    .child(icon(Lucide::ChevronDown).text_color(color::muted_foreground())),
            );

        let environments = self.environments.clone();
        let (project_id, current_id) = (self.project_id.clone(), self.current_environment_id.clone());
        let changed = self.changed(cx);
        menu::dropdown("environment-selector-menu", trigger, false, Some(px(300.)), move |dismiss, _, _| {
            let mut entries = vec![Entry::Label("Environments".into()), Entry::Separator];
            for (i, env) in environments.iter().enumerate() {
                let route = Route::Environment {
                    project_id: project_id.clone(),
                    environment_id: env.environment_id.clone(),
                };
                let is_current = env.environment_id == current_id;
                let (d1, d2, d3) = (dismiss.clone(), dismiss.clone(), dismiss.clone());
                let (edit_env, delete_env) = (env.clone(), env.clone());
                let (c1, c2) = (changed.clone(), changed.clone());
                let (others, project_id2, current_id2) = (environments.clone(), project_id.clone(), current_id.clone());
                let row = div()
                    .flex()
                    .items_center()
                    .child(
                        dropdown_menu::item(("environment", i))
                            .flex_1()
                            .px_2()
                            .py_1p5()
                            .on_click(move |_, window, cx| {
                                d1(window, cx);
                                router::navigate(route.clone(), window, cx);
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .w_full()
                                    .child(format!("{} ({})", env.name, services_count(env)))
                                    .when(is_current, |el| el.child(div().size_2().rounded_full().bg(color::blue_500()))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .px_2()
                            .when(!env.is_default, |el| {
                                el.child(
                                    Button::new(("edit-environment", i))
                                        .variant(Variant::Ghost)
                                        .size(crate::components::ui::button::Size::Sm)
                                        .h_6()
                                        .w_6()
                                        .p_0()
                                        .on_click(move |_, window, cx| {
                                            d2(window, cx);
                                            open_form(Some(edit_env.clone()), String::new(), c1.clone(), window, cx);
                                        })
                                        .child(icon(Lucide::Pencil).size_3()),
                                )
                            })
                            .when(can_delete && !env.is_default, |el| {
                                el.child(
                                    Button::new(("delete-environment", i))
                                        .variant(Variant::Ghost)
                                        .size(crate::components::ui::button::Size::Sm)
                                        .h_6()
                                        .w_6()
                                        .p_0()
                                        .text_color(color::red_500())
                                        .on_click(move |_, window, cx| {
                                            d3(window, cx);
                                            confirm_delete(
                                                delete_env.clone(),
                                                others.clone(),
                                                project_id2.clone(),
                                                current_id2.clone(),
                                                c2.clone(),
                                                window,
                                                cx,
                                            );
                                        })
                                        .child(icon(Lucide::Trash).size_3()),
                                )
                            }),
                    );
                entries.push(Entry::Element(row.into_any_element()));
            }
            entries.push(Entry::Separator);
            if can_create {
                let (project_id, changed) = (project_id.clone(), changed.clone());
                entries.push(Entry::item(Some(icon(Lucide::Plus)), "Create Environment", move |window, cx| {
                    open_form(None, project_id.clone(), changed.clone(), window, cx)
                }));
            }
            entries
        })
    }
}

/// Diálogo "Create Environment" / "Edit Environment".
struct EnvironmentForm {
    project_id: String,
    editing: Option<EnvironmentOne>,
    name: Entity<InputState>,
    description: Entity<TextareaState>,
    pending: bool,
    on_changed: OnSaved,
    _subs: Vec<Subscription>,
}

fn open_form(editing: Option<EnvironmentOne>, project_id: String, on_changed: OnSaved, window: &mut Window, cx: &mut App) {
    let (title, description) = if editing.is_some() {
        ("Edit Environment", "Update the environment details.")
    } else {
        ("Create Environment", "Create a new environment for your project.")
    };
    let view = cx.new(|cx| {
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Environment name")
                .default_value(editing.as_ref().map(|e| e.name.clone()).unwrap_or_default())
        });
        let description = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Environment description")
                .default_value(editing.as_ref().and_then(|e| e.description.clone()).unwrap_or_default())
        });
        let subs = vec![cx.observe(&name, |_, _, cx| cx.notify())];
        EnvironmentForm {
            project_id,
            editing,
            name,
            description,
            pending: false,
            on_changed,
            _subs: subs,
        }
    });
    window.open_dialog(cx, move |dialog, _, _| {
        dialog.w(px(512.)).title(dialog::header(title, Some(description.into()))).child(view.clone())
    });
}

impl EnvironmentForm {
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().trim().to_string();
        if name.is_empty() || self.pending {
            return;
        }
        let description = self.description.read(cx).value().trim().to_string();
        let description = (!description.is_empty()).then_some(description);
        self.pending = true;
        cx.notify();
        let editing = self.editing.as_ref().map(|e| e.environment_id.clone());
        let project_id = self.project_id.clone();
        let is_edit = editing.is_some();
        let request = api::call(cx, move |c| async move {
            match editing {
                Some(environment_id) => {
                    environment::update(
                        &c,
                        &UpdateEnvironment {
                            environment_id,
                            name: Some(name),
                            description,
                            env: None,
                        },
                    )
                    .await
                }
                None => environment::create(&c, &CreateEnvironment { project_id, name, description }).await,
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success(
                            if is_edit {
                                "Environment updated successfully"
                            } else {
                                "Environment created successfully"
                            },
                            None,
                            cx,
                        );
                        window.close_dialog(cx);
                        (this.on_changed)(window, cx);
                    }
                    Err(err) => {
                        let action = if is_edit { "update" } else { "create" };
                        sonner::error(format!("Failed to {action} environment: {err:#}"), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for EnvironmentForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_edit = self.editing.is_some();
        let empty = self.name.read(cx).value().trim().is_empty();
        let label = match (is_edit, self.pending) {
            (true, true) => "Updating...",
            (true, false) => "Update",
            (false, true) => "Creating...",
            (false, false) => "Create",
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(form::field(form::label("Name"), Input::new(&self.name).h_10(), None, None))
            .child(form::field(
                form::label("Description (optional)"),
                Textarea::new(&self.description).min_h(px(80.)),
                None,
                None,
            ))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("cancel-environment")
                            .variant(Variant::Outline)
                            .on_click(|_, window, cx| window.close_dialog(cx))
                            .child("Cancel"),
                    )
                    .child(
                        Button::new("submit-environment")
                            .disabled(empty || self.pending)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .child(label),
                    ),
            )
    }
}

/// Diálogo "Delete Environment".
fn confirm_delete(
    env: EnvironmentOne,
    environments: Vec<EnvironmentOne>,
    project_id: String,
    current_environment_id: String,
    on_changed: OnSaved,
    window: &mut Window,
    cx: &mut App,
) {
    let have_services = services_count(&env) > 0;
    let pending = cx.new(|_| false);
    window.open_dialog(cx, move |dialog, _, cx| {
        let is_pending = *pending.read(cx);
        let (env, environments, project_id, current) =
            (env.clone(), environments.clone(), project_id.clone(), current_environment_id.clone());
        let (on_changed, pending) = (on_changed.clone(), pending.clone());
        dialog
            .w(px(512.))
            .title(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Delete Environment"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(div().text_sm().text_color(color::muted_foreground()).child(format!(
                        "Are you sure you want to delete the environment \"{}\"? This action cannot be undone and will also delete all services in this environment.",
                        env.name
                    )))
                    .when(have_services, |el| {
                        el.child(alert_block(
                            AlertType::Warning,
                            "This environment have active services, please delete them first.",
                        ))
                    })
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new("cancel-delete-environment")
                                    .variant(Variant::Outline)
                                    .on_click(|_, window, cx| window.close_dialog(cx))
                                    .child("Cancel"),
                            )
                            .child(
                                Button::new("confirm-delete-environment")
                                    .variant(Variant::Destructive)
                                    .disabled(is_pending || have_services)
                                    .on_click(move |_, window, cx| {
                                        pending.update(cx, |p, cx| {
                                            *p = true;
                                            cx.notify();
                                        });
                                        delete_environment(
                                            &env,
                                            &environments,
                                            &project_id,
                                            &current,
                                            on_changed.clone(),
                                            window,
                                            cx,
                                        );
                                    })
                                    .child(if is_pending { "Deleting..." } else { "Delete" }),
                            ),
                    ),
            )
            .rounded(radius::xl())
    });
}

fn delete_environment(
    env: &EnvironmentOne,
    environments: &[EnvironmentOne],
    project_id: &str,
    current_environment_id: &str,
    on_changed: OnSaved,
    window: &mut Window,
    cx: &mut App,
) {
    let id = env.environment_id.clone();
    let request = api::call(cx, move |c| async move { environment::remove(&c, &id).await });
    // Se borramos o ambiente actual, imos ao primeiro que quede.
    let redirect = (env.environment_id == current_environment_id).then(|| {
        environments
            .iter()
            .find(|e| e.environment_id != env.environment_id)
            .map(|e| Route::Environment {
                project_id: project_id.to_string(),
                environment_id: e.environment_id.clone(),
            })
            .unwrap_or(Route::Projects)
    });
    window
        .spawn(cx, async move |cx| {
            let result = request.await;
            cx.update(|window, cx| {
                window.close_dialog(cx);
                match result {
                    Ok(()) => {
                        sonner::success("Environment deleted successfully", None, cx);
                        match redirect {
                            Some(route) => router::navigate(route, window, cx),
                            None => on_changed(window, cx),
                        }
                    }
                    Err(_) => {
                        sonner::error("Failed to delete environment", cx);
                    }
                }
            })
            .ok();
        })
        .detach();
}
