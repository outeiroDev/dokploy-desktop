//! `/dashboard/project/$projectId/environment/$environmentId`
//! · `apps/dokploy/src/routes/dashboard/project/$projectId/environment/$environmentId/index.tsx`
//!
//! Grella de servizos do ambiente con busca (Ctrl/Cmd+K), orde (gardada en
//! `servicesSort`), filtros por tipo e servidor, selección múltiple con accións en
//! bloque (start, deploy, stop, delete, duplicate, move) e menú contextual por servizo.

use std::rc::Rc;

use dokploy_api::routers::{self, environment, project};
use dokploy_api::schema::environment::{EnvService, EnvironmentOne};
use dokploy_api::schema::{Project, ServiceKind};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::popover::Popover;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::project::{
    add_ai_assistant, add_application, add_compose, add_database, add_import, add_template,
    advanced_environment_selector::AdvancedEnvironmentSelector, duplicate_project, environment_variables,
};
use crate::components::dashboard::projects::handle_project::OnSaved;
use crate::components::dashboard::projects::project_environment;
use crate::components::dashboard::shared::form_select::{FormSelect, FormSelectEvent, SelectOption};
use crate::components::shared::advance_breadcrumb::{self, AdvanceBreadcrumb};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::date_tooltip::date_tooltip;
use crate::components::shared::dialog_action;
use crate::components::shared::service_type_icon::{SERVICE_TYPE_OPTIONS, data_url_image, type_icon};
use crate::components::shared::status_tooltip::status_tooltip;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::dropdown_menu::{self as menu, Entry};
use crate::components::ui::icon::{Lucide, icon, trash_2};
use crate::components::ui::select::{Select, SelectEvent};
use crate::components::ui::{card, dialog, form, sonner};
use crate::globals::{color, radius};
use crate::router::{self, Route};
use crate::utils::api::{self, Remote};
use crate::utils::{session, storage};

/// `<SelectItem value=...>` do selector de orde.
const SORTS: [(&str, &str); 7] = [
    ("lastDeploy-desc", "Recently deployed"),
    ("createdAt-desc", "Newest first"),
    ("createdAt-asc", "Oldest first"),
    ("name-asc", "Name (A-Z)"),
    ("name-desc", "Name (Z-A)"),
    ("type-asc", "Type (A-Z)"),
    ("type-desc", "Type (Z-A)"),
];

const ALL_SERVERS: &str = "all";
const DOKPLOY_SERVER: &str = "dokploy-server";

pub fn page(project_id: &str, environment_id: &str, window: &mut Window, cx: &mut App) -> AnyView {
    let (project_id, environment_id) = (project_id.to_string(), environment_id.to_string());
    cx.new(|cx| EnvironmentPage::new(project_id, environment_id, window, cx)).into()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Start,
    Stop,
    Deploy,
}

impl Action {
    /// `actionLabels`
    fn labels(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Start => ("Starting", "started", "starting"),
            Self::Stop => ("Stopping", "stopped", "stopping"),
            Self::Deploy => ("Deploying", "queued for deployment", "deploying"),
        }
    }
}

#[derive(Clone)]
enum Bulk {
    Start,
    Stop,
    Deploy,
    Delete { volumes: bool },
    Move { target: String },
}

pub struct EnvironmentPage {
    project_id: String,
    environment_id: String,
    /// `Failed` = "Environment not found".
    data: Remote<Box<EnvironmentOne>>,
    /// `api.project.all` (diálogo Move).
    projects: Vec<Project>,
    breadcrumb: Entity<AdvanceBreadcrumb>,
    environment_selector: Entity<AdvancedEnvironmentSelector>,
    search: Entity<InputState>,
    sort: &'static str,
    sort_select: Entity<Select>,
    server_select: Entity<Select>,
    type_search: Entity<InputState>,
    selected_types: Vec<ServiceKind>,
    selected: Vec<String>,
    bulk_loading: bool,
    _subs: Vec<Subscription>,
}

impl EnvironmentPage {
    fn new(project_id: String, environment_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let route = Route::Environment {
            project_id: project_id.clone(),
            environment_id: environment_id.clone(),
        };
        let breadcrumb = advance_breadcrumb::view(&route, window, cx);
        let on_changed = Self::on_changed(cx);
        let environment_selector = {
            let (p, e) = (project_id.clone(), environment_id.clone());
            cx.new(|cx| AdvancedEnvironmentSelector::new(p, e, on_changed, cx))
        };
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Filter services..."));
        let type_search = cx.new(|cx| InputState::new(window, cx).placeholder("Search type..."));
        let sort = storage::get("servicesSort")
            .and_then(|s| SORTS.iter().find(|(k, _)| *k == s).map(|(k, _)| *k))
            .unwrap_or("lastDeploy-desc");
        let sort_select = cx.new(|_| Select::new(sort, 280.).placeholder("Sort by...").options(SORTS));
        let server_select = cx.new(|_| Select::new(ALL_SERVERS, 200.).placeholder("Filter by server..."));

        let subs = vec![
            cx.subscribe(&search, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.subscribe(&type_search, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.subscribe(&sort_select, |this, select, _: &SelectEvent, cx| {
                let value = select.read(cx).value().to_string();
                if let Some((key, _)) = SORTS.iter().find(|(k, _)| *k == value) {
                    this.sort = key;
                    storage::set("servicesSort", key);
                }
                cx.notify();
            }),
            cx.subscribe(&server_select, |_, _, _: &SelectEvent, cx| cx.notify()),
            cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
            // `FocusShortcutInput`: Ctrl/Cmd+K enfoca o filtro.
            cx.observe_keystrokes(|this, e, window, cx| {
                let k = &e.keystroke;
                if k.key == "k" && (k.modifiers.control || k.modifiers.platform) && !window.has_focused_input(cx) {
                    this.search.update(cx, |s, cx| s.focus(window, cx));
                }
            }),
        ];

        let mut this = Self {
            project_id,
            environment_id,
            data: Remote::Loading,
            projects: Vec::new(),
            breadcrumb,
            environment_selector,
            search,
            sort,
            sort_select,
            server_select,
            type_search,
            selected_types: Vec::new(),
            selected: Vec::new(),
            bulk_loading: false,
            _subs: subs,
        };
        this.load(cx);
        this
    }

    /// Refresco tras crear/borrar servizos ou ambientes (`invalidate`).
    fn on_changed(cx: &mut Context<Self>) -> OnSaved {
        let this = cx.entity().downgrade();
        Rc::new(move |_, cx| {
            this.update(cx, |this, cx| {
                this.load(cx);
                this.breadcrumb.update(cx, |b, cx| b.reload(cx));
            })
            .ok();
        })
    }

    /// `environment.one` + `project.all`. Se o ambiente non existe ou non é accesible,
    /// redirixe ao por defecto do proxecto (o `loader` da ruta en Dokploy).
    fn load(&mut self, cx: &mut Context<Self>) {
        let environment_id = self.environment_id.clone();
        let project_id = self.project_id.clone();
        let request = api::call(cx, move |c| async move {
            match environment::one(&c, &environment_id).await {
                Ok(env) => Ok(Ok(env)),
                Err(_) => {
                    let envs = environment::by_project_id(&c, &project_id).await.unwrap_or_default();
                    let target = envs.iter().find(|e| e.is_default).or(envs.first()).map(|e| e.environment_id.clone());
                    Ok(Err(target))
                }
            }
        });
        let projects = api::call(cx, |c| async move { project::all(&c).await });
        cx.spawn(async move |this, cx| {
            let (result, projects) = (request.await, projects.await);
            this.update(cx, |this, cx| {
                if let Ok(p) = projects {
                    this.projects = p;
                }
                match result {
                    Ok(Ok(env)) => {
                        this.update_server_options(&env, cx);
                        // Fóra da selección os servizos que xa non existen.
                        this.selected.retain(|id| env.service(id).is_some());
                        this.data = Remote::Ready(Box::new(env));
                    }
                    Ok(Err(Some(target))) if target != this.environment_id => {
                        let route = Route::Environment {
                            project_id: this.project_id.clone(),
                            environment_id: target,
                        };
                        cx.defer(move |cx| {
                            if let Some(window) = cx.active_window() {
                                window.update(cx, |_, window, cx| router::navigate(route, window, cx)).ok();
                            }
                        });
                    }
                    _ => this.data = Remote::Failed("Environment not found".into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `availableServers` + `hasServicesWithoutServer`.
    fn update_server_options(&mut self, env: &EnvironmentOne, cx: &mut Context<Self>) {
        let mut options: Vec<(String, String)> = vec![(ALL_SERVERS.into(), "All servers".into())];
        if env.services.iter().any(|s| s.server_id.is_none()) {
            options.push((DOKPLOY_SERVER.into(), "Dokploy server".into()));
        }
        for s in &env.services {
            if let (Some(id), Some(name)) = (&s.server_id, &s.server_name)
                && !options.iter().any(|(v, _)| v == id)
            {
                options.push((id.clone(), name.clone()));
            }
        }
        self.server_select.update(cx, |s, cx| s.set_options(options, cx));
    }

    fn has_server_filter(&self, env: &EnvironmentOne) -> bool {
        env.services.iter().any(|s| s.server_id.is_none() || s.server_name.is_some())
    }

    /// `filteredServices`: texto + tipos + servidor, e a orde elixida.
    fn filtered(&self, env: &EnvironmentOne, cx: &App) -> Vec<EnvService> {
        let query = self.search.read(cx).value().to_lowercase();
        let server = self.server_select.read(cx).value().to_string();
        let mut list: Vec<EnvService> = env
            .services
            .iter()
            .filter(|s| {
                (s.name.to_lowercase().contains(&query)
                    || s.description.as_deref().is_some_and(|d| d.to_lowercase().contains(&query)))
                    && (self.selected_types.is_empty() || self.selected_types.contains(&s.kind))
                    && (server.is_empty()
                        || server == ALL_SERVERS
                        || (server == DOKPLOY_SERVER && s.server_id.is_none())
                        || s.server_id.as_deref() == Some(server.as_str()))
            })
            .cloned()
            .collect();
        sort_services(&mut list, self.sort);
        list
    }

    fn toggle_selected(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(pos) = self.selected.iter().position(|s| s == id) {
            self.selected.remove(pos);
        } else {
            self.selected.push(id.to_string());
        }
        cx.notify();
    }

    /// `handleServiceAction`: toast `loading` → éxito/erro.
    fn service_action(&mut self, service: EnvService, action: Action, cx: &mut Context<Self>) {
        let (loading, success, error) = action.labels();
        let toast = sonner::loading(format!("{loading} {}...", service.name), cx);
        let (kind, id) = (service.kind, service.id.clone());
        let request = api::call(cx, move |c| async move {
            match action {
                Action::Start => routers::start(&c, kind, &id).await,
                Action::Stop => routers::stop(&c, kind, &id).await,
                Action::Deploy => routers::deploy(&c, kind, &id).await,
            }
        });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        sonner::resolve(toast, sonner::Kind::Success, format!("{} {success} successfully", service.name), cx);
                        this.load(cx);
                    }
                    Err(err) => sonner::resolve(
                        toast,
                        sonner::Kind::Error,
                        format!("Error {error} {}: {}", service.name, api::error_message(&err)),
                        cx,
                    ),
                }
            })
            .ok();
        })
        .detach();
    }

    /// `handleServiceDelete`
    fn delete_service(&mut self, service: EnvService, volumes: bool, cx: &mut Context<Self>) {
        let toast = sonner::loading(format!("Deleting {}...", service.name), cx);
        let (kind, id) = (service.kind, service.id.clone());
        let request = api::call(cx, move |c| async move { routers::remove(&c, kind, &id, volumes).await.map(drop) });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| match result {
                Ok(()) => {
                    sonner::resolve(toast, sonner::Kind::Success, format!("{} deleted successfully", service.name), cx);
                    this.load(cx);
                    this.breadcrumb.update(cx, |b, cx| b.reload(cx));
                }
                Err(err) => sonner::resolve(
                    toast,
                    sonner::Kind::Error,
                    format!("Error deleting {}: {}", service.name, api::error_message(&err)),
                    cx,
                ),
            })
            .ok();
        })
        .detach();
    }

    fn selected_services(&self, cx: &App) -> Vec<EnvService> {
        let Remote::Ready(env) = &self.data else { return Vec::new() };
        let filtered = self.filtered(env, cx);
        self.selected
            .iter()
            .filter_map(|id| filtered.iter().find(|s| &s.id == id).cloned())
            .collect()
    }

    /// `handleBulkStart|Stop|Deploy|Delete|Move`: en serie, coma en Dokploy.
    fn bulk(&mut self, action: Bulk, cx: &mut Context<Self>) {
        let services = self.selected_services(cx);
        self.bulk_loading = true;
        cx.notify();
        let op = action.clone();
        let request = api::call(cx, move |c| async move {
            let mut results = Vec::new();
            for s in services {
                let r = match &op {
                    Bulk::Start => routers::start(&c, s.kind, &s.id).await,
                    Bulk::Stop => routers::stop(&c, s.kind, &s.id).await,
                    Bulk::Deploy => routers::deploy(&c, s.kind, &s.id).await,
                    Bulk::Delete { volumes } => routers::remove(&c, s.kind, &s.id, *volumes).await.map(drop),
                    Bulk::Move { target } => routers::move_to(&c, s.kind, &s.id, target).await,
                };
                results.push((s.id, r.map_err(|e| api::error_message(&anyhow::Error::from(e)))));
            }
            Ok(results)
        });
        cx.spawn(async move |this, cx| {
            let results = request.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                let ok = results.iter().filter(|(_, r)| r.is_ok()).count();
                let failed = results.len() - ok;
                for (id, r) in &results {
                    if let Err(msg) = r {
                        let text = match &action {
                            Bulk::Start => format!("Error starting service {id}"),
                            Bulk::Stop => format!("Error stopping service {id}"),
                            Bulk::Deploy => format!("Error deploying service {id}: {msg}"),
                            Bulk::Delete { .. } => format!("Error deleting service {id}: {msg}"),
                            Bulk::Move { .. } => format!("Error moving service {id}: {msg}"),
                        };
                        sonner::error(text, cx);
                    }
                }
                let s = |n: usize| if n == 1 { "" } else { "s" };
                if ok > 0 {
                    let text = match &action {
                        Bulk::Start => format!("{ok} services started successfully"),
                        Bulk::Stop => format!("{ok} services stopped successfully"),
                        Bulk::Deploy => format!("{ok} service{} queued for deployment", s(ok)),
                        Bulk::Delete { .. } => format!("{ok} services deleted successfully"),
                        Bulk::Move { .. } => format!("{ok} services moved successfully"),
                    };
                    sonner::success(text, None, cx);
                }
                if matches!(action, Bulk::Deploy) && failed > 0 {
                    sonner::error(format!("{failed} service{} failed to deploy", s(failed)), cx);
                }
                if ok > 0 {
                    this.load(cx);
                    if matches!(action, Bulk::Delete { .. } | Bulk::Move { .. }) {
                        this.breadcrumb.update(cx, |b, cx| b.reload(cx));
                    }
                }
                this.selected.clear();
                this.bulk_loading = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// `sortServices`: `lastDeploy` pon sempre primeiro os que teñen despregues.
fn sort_services(list: &mut [EnvService], sort: &str) {
    let (field, direction) = sort.split_once('-').unwrap_or(("lastDeploy", "desc"));
    let desc = direction == "desc";
    list.sort_by(|a, b| {
        use std::cmp::Ordering;
        match field {
            "lastDeploy" => match (a.last_deploy, b.last_deploy) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(x), Some(y)) => if desc { y.cmp(&x) } else { x.cmp(&y) },
            },
            _ => {
                let ord = match field {
                    "name" => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                    "type" => a.kind.router().cmp(b.kind.router()),
                    "createdAt" => a.created_at.cmp(&b.created_at),
                    _ => Ordering::Equal,
                };
                if desc { ord.reverse() } else { ord }
            }
        }
    });
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// Pé dos diálogos: `DialogFooter` (`flex justify-end gap-2`).
fn footer() -> Div {
    div().flex().justify_end().gap_2()
}

fn cancel_button(id: &'static str) -> Button {
    Button::new(id)
        .variant(Variant::Outline)
        .on_click(|_, window, cx| window.close_dialog(cx))
        .child("Cancel")
}

// ---------------------------------------------------------------------------
// Diálogos

impl EnvironmentPage {
    /// "Delete Service" (menú contextual).
    fn open_delete_service(&self, service: EnvService, window: &mut Window, cx: &mut Context<Self>) {
        let page = cx.entity().downgrade();
        let volumes = cx.new(|_| false);
        window.open_dialog(cx, move |dialog, _, cx| {
            let checked = *volumes.read(cx);
            let (service, page, volumes2) = (service.clone(), page.clone(), volumes.clone());
            let is_compose = service.kind == ServiceKind::Compose;
            dialog
                .w(px(512.))
                .title(dialog::header("Delete Service", None))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(
                            div()
                                .text_sm()
                                .text_color(color::muted_foreground())
                                .child("Are you sure you want to delete ")
                                .child(div().font_weight(FontWeight::SEMIBOLD).child(service.name.clone()))
                                .child("? This action cannot be undone.")
                                .flex()
                                .flex_wrap()
                                .gap_x_1(),
                        )
                        .when(is_compose, |el| {
                            let volumes = volumes.clone();
                            el.child(
                                Checkbox::new("delete-service-volumes")
                                    .checked(checked)
                                    .label("Delete volumes associated with this compose")
                                    .on_click(move |v, _, cx| {
                                        volumes.update(cx, |c, cx| {
                                            *c = *v;
                                            cx.notify();
                                        })
                                    }),
                            )
                        })
                        .child(
                            footer().child(cancel_button("cancel-delete-service")).child(
                                Button::new("confirm-delete-service")
                                    .variant(Variant::Destructive)
                                    .on_click(move |_, window, cx| {
                                        let volumes = *volumes2.read(cx);
                                        window.close_dialog(cx);
                                        page.update(cx, |p, cx| p.delete_service(service.clone(), volumes, cx)).ok();
                                    })
                                    .child("Delete"),
                            ),
                        ),
                )
        });
    }

    /// `DialogAction` "Delete Services": aviso se hai servizos en marcha e despois o diálogo de borrado.
    fn open_bulk_delete_confirm(&self, window: &mut Window, cx: &mut Context<Self>) {
        let services = self.selected_services(cx);
        let running: Vec<String> = services
            .iter()
            .filter(|s| s.status.as_deref() == Some("running"))
            .map(|s| s.name.clone())
            .collect();
        let count = self.selected.len();
        let page = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, _| {
            let (page, services) = (page.clone(), services.clone());
            let blocked = !running.is_empty();
            dialog
                .w(px(512.))
                .close_button(false)
                .title(dialog::header("Delete Services", None))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(div().text_sm().text_color(color::muted_foreground()).child(format!(
                            "Are you sure you want to delete {count} services? This action cannot be undone."
                        )))
                        .when(blocked, |el| {
                            el.child(alert_block(
                                AlertType::Warning,
                                format!(
                                    "Warning: {} of the selected services are currently running. Please stop these services first before deleting: {}",
                                    running.len(),
                                    running.join(", ")
                                ),
                            ))
                        })
                        .child(
                            footer().pt_2().child(cancel_button("cancel-bulk-delete-action")).child(
                                Button::new("confirm-bulk-delete-action")
                                    .variant(Variant::Destructive)
                                    .disabled(blocked)
                                    .on_click(move |_, window, cx| {
                                        window.close_dialog(cx);
                                        open_bulk_delete(page.clone(), services.clone(), window, cx);
                                    })
                                    .child("Confirm"),
                            ),
                        ),
                )
        });
    }

    /// "Move Services".
    fn open_move(&self, window: &mut Window, cx: &mut Context<Self>) {
        let page = cx.entity().downgrade();
        let projects = self.projects.clone();
        let count = self.selected.len();
        let current_env = self.environment_id.clone();
        let view = cx.new(|cx| MoveServices::new(projects, current_env, count, page, cx));
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .w(px(512.))
                .title(dialog::header("Move Services", None))
                .child(view.clone())
        });
    }
}

/// "Delete Services": lista e opción de borrar volumes dos compose.
fn open_bulk_delete(page: WeakEntity<EnvironmentPage>, services: Vec<EnvService>, window: &mut Window, cx: &mut App) {
    let volumes = cx.new(|_| false);
    window.open_dialog(cx, move |dialog, _, cx| {
        let checked = *volumes.read(cx);
        let (page, volumes2) = (page.clone(), volumes.clone());
        let n = services.len();
        let composes = services.iter().filter(|s| s.kind == ServiceKind::Compose).count();
        dialog
            .w(px(512.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Delete Services"))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child(format!(
                                "Are you sure you want to delete {n} service{}? This action cannot be undone.",
                                plural(n)
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .id("bulk-delete-list")
                            .flex()
                            .flex_col()
                            .gap_2()
                            .max_h(px(160.))
                            .overflow_y_scroll()
                            .children(services.iter().map(|s| {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_sm()
                                    .child(
                                        div()
                                            .px_2()
                                            .py_1()
                                            .text_xs()
                                            .bg(color::secondary())
                                            .rounded(radius::sm())
                                            .child(s.kind.router()),
                                    )
                                    .child(s.name.clone())
                            })),
                    )
                    .when(composes > 0, |el| {
                        let volumes = volumes.clone();
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    Checkbox::new("bulk-delete-volumes")
                                        .checked(checked)
                                        .label("Delete volumes associated with services")
                                        .on_click(move |v, _, cx| {
                                            volumes.update(cx, |c, cx| {
                                                *c = *v;
                                                cx.notify();
                                            })
                                        }),
                                )
                                .child(div().text_xs().text_color(color::muted_foreground()).child(format!(
                                    "Volume deletion is available for: {composes} compose service{}",
                                    plural(composes)
                                ))),
                        )
                    })
                    .child(
                        footer().child(cancel_button("cancel-bulk-delete")).child(
                            Button::new("confirm-bulk-delete")
                                .variant(Variant::Destructive)
                                .on_click(move |_, window, cx| {
                                    let volumes = *volumes2.read(cx);
                                    window.close_dialog(cx);
                                    page.update(cx, |p, cx| p.bulk(Bulk::Delete { volumes }, cx)).ok();
                                })
                                .child("Delete Services"),
                        ),
                    ),
            )
    });
}

/// Diálogo "Move Services": proxecto e ambiente destino.
struct MoveServices {
    projects: Vec<Project>,
    current_environment_id: String,
    count: usize,
    project: Entity<FormSelect>,
    environment: Entity<FormSelect>,
    page: WeakEntity<EnvironmentPage>,
    _subs: Vec<Subscription>,
}

impl MoveServices {
    fn new(
        projects: Vec<Project>,
        current_environment_id: String,
        count: usize,
        page: WeakEntity<EnvironmentPage>,
        cx: &mut Context<Self>,
    ) -> Self {
        let options = projects
            .iter()
            .map(|p| SelectOption::new(p.project_id.clone(), p.name.clone()))
            .collect();
        let project = cx.new(|_| FormSelect::new("Select target project").with_options(options, ""));
        let environment = cx.new(|_| FormSelect::new("Select target environment"));
        let subs = vec![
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
                                .filter(|e| e.environment_id != this.current_environment_id)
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
        Self {
            projects,
            current_environment_id,
            count,
            project,
            environment,
            page,
            _subs: subs,
        }
    }
}

impl Render for MoveServices {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let target_project = self.project.read(cx).value().to_string();
        let target_env = self.environment.read(cx).value().to_string();
        let no_projects = self.projects.is_empty();
        let disabled = no_projects || target_project.is_empty() || target_env.is_empty();
        let page = self.page.clone();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(div().text_sm().text_color(color::muted_foreground()).child(format!(
                "Select the target project and environment to move {} services",
                self.count
            )))
            .map(|el| {
                if no_projects {
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .py_4()
                            .child(icon(Lucide::FolderInput).size_8().text_color(color::muted_foreground()))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(color::muted_foreground())
                                    .text_center()
                                    .child("No other projects available. Create a new project first to move services."),
                            ),
                    )
                } else {
                    el.child(form::field(form::label("Target Project"), self.project.clone(), None, None))
                        .when(!target_project.is_empty(), |el| {
                            el.child(form::field(form::label("Target Environment"), self.environment.clone(), None, None))
                        })
                }
            })
            .child(
                footer().child(cancel_button("cancel-move")).child(
                    Button::new("confirm-move")
                        .disabled(disabled)
                        .on_click(move |_, window, cx| {
                            if target_project.is_empty() {
                                sonner::error("Please select a target project", cx);
                                return;
                            }
                            if target_env.is_empty() {
                                sonner::error("Please select a target environment", cx);
                                return;
                            }
                            window.close_dialog(cx);
                            let target = target_env.clone();
                            page.update(cx, |p, cx| p.bulk(Bulk::Move { target }, cx)).ok();
                        })
                        .child("Move Services"),
                ),
            )
    }
}

// ---------------------------------------------------------------------------
// Render

impl EnvironmentPage {
    fn header(&self, env: &EnvironmentOne, cx: &mut Context<Self>) -> Div {
        let permissions = &session::session(cx).read(cx).permissions;
        let can_create = permissions.can("service", "create");
        let can_project_env = permissions.can("projectEnvVars", "read");
        let can_ai = permissions.can("ai", "read");
        let project_name = env.project.as_ref().map(|p| p.name.clone()).unwrap_or_default();
        let on_changed = Self::on_changed(cx);

        let env_vars = environment_variables::can_read(cx).then(|| {
            let (id, on_changed) = (self.environment_id.clone(), on_changed.clone());
            Button::new("environment-variables")
                .variant(Variant::Ghost)
                .size(Size::Icon)
                .on_click(move |_, window, cx| environment_variables::open(id.clone(), on_changed.clone(), window, cx))
                .child(icon(Lucide::SquareTerminal).size_5().text_color(color::muted_foreground()))
        });

        let create_menu = can_create.then(|| {
            let (environment_id, project_name, on_created) =
                (self.environment_id.clone(), project_name.clone(), on_changed.clone());
            let trigger = Button::new("create-service").child(icon(Lucide::Plus)).child("Create Service");
            menu::dropdown("create-service-menu", trigger, true, Some(px(200.)), move |_, _, _| {
                let muted = |name: Lucide| icon(name).text_color(color::muted_foreground());
                let item = |glyph: Lucide, label: &'static str, open: fn(String, String, OnSaved, &mut Window, &mut App)| {
                    let (e, p, o) = (environment_id.clone(), project_name.clone(), on_created.clone());
                    Entry::item(Some(muted(glyph)), label, move |window, cx| open(e.clone(), p.clone(), o.clone(), window, cx))
                };
                let mut entries = vec![
                    Entry::Label("Actions".into()),
                    Entry::Separator,
                    item(Lucide::Folder, "Application", add_application::open),
                    item(Lucide::Database, "Database", add_database::open),
                    item(Lucide::CircuitBoard, "Compose", add_compose::open),
                    item(Lucide::Puzzle, "Template", add_template::open),
                ];
                if can_ai {
                    entries.push(item(Lucide::Bot, "AI Assistant", add_ai_assistant::open));
                }
                entries.push(item(Lucide::FileInput, "Import", add_import::open));
                entries
            })
        });

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_4()
            .w_full()
            .p_6()
            // CardHeader
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .min_w_0()
                    .flex_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .child(icon(Lucide::FolderInput).size_6().flex_shrink_0().text_color(color::muted_foreground()))
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::MEDIUM)
                                    .max_w(px(250.))
                                    .truncate()
                                    .child(project_name),
                            )
                            .child(self.environment_selector.clone())
                            .children(env_vars),
                    )
                    .child(card::description(
                        env.description
                            .clone()
                            .filter(|d| !d.is_empty())
                            .unwrap_or_else(|| "No description provided".into()),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_4()
                    .when(can_project_env, |el| {
                        let (project_id, on_changed) = (self.project_id.clone(), on_changed.clone());
                        el.child(
                            Button::new("project-environment")
                                .variant(Variant::Outline)
                                .on_click(move |_, window, cx| {
                                    project_environment::open(project_id.clone(), on_changed.clone(), window, cx)
                                })
                                .child("Project Environment"),
                        )
                    })
                    .children(create_menu),
            )
    }

    fn bulk_menu(&self, env: &EnvironmentOne, filtered: &[EnvService], cx: &mut Context<Self>) -> AnyElement {
        let count = self.selected.len();
        let trigger = Button::new("bulk-actions")
            .variant(Variant::Outline)
            .loading(self.bulk_loading)
            .child("Bulk Actions");
        if count == 0 || self.bulk_loading {
            return trigger.disabled(count == 0).into_any_element();
        }
        let can_delete = session::session(cx).read(cx).permissions.can("service", "delete");
        let page = cx.entity().downgrade();
        let environment_id = self.environment_id.clone();
        let all_services = env.services.clone();
        let selected = self.selected.clone();
        let _ = filtered;
        menu::dropdown("bulk-actions-menu", trigger, true, None, move |_, _, _| {
            let action = |bulk: Bulk, title: &'static str, description: String| {
                let page = page.clone();
                move |window: &mut Window, cx: &mut App| {
                    let (page, bulk) = (page.clone(), bulk.clone());
                    dialog_action::confirm(window, cx, title, description.clone(), move |_, cx| {
                        page.update(cx, |p, cx| p.bulk(bulk.clone(), cx)).ok();
                    })
                }
            };
            let mut entries = vec![
                Entry::Label("Actions".into()),
                Entry::Separator,
                Entry::item(
                    Some(icon(Lucide::CircleCheck)),
                    "Start",
                    action(Bulk::Start, "Start Services", format!("Are you sure you want to start {count} services?")),
                ),
                Entry::item(
                    Some(icon(Lucide::Play)),
                    "Deploy",
                    action(
                        Bulk::Deploy,
                        "Deploy Services",
                        format!(
                            "Are you sure you want to deploy {count} service{}? This will redeploy/restart the selected services.",
                            plural(count)
                        ),
                    ),
                ),
                Entry::item(
                    Some(icon(Lucide::Ban)),
                    "Stop",
                    action(Bulk::Stop, "Stop Services", format!("Are you sure you want to stop {count} services?")),
                )
                .color(color::destructive()),
            ];
            if can_delete {
                let page2 = page.clone();
                entries.push(
                    Entry::item(Some(trash_2()), "Delete", move |window, cx| {
                        page2.update(cx, |p, cx| p.open_bulk_delete_confirm(window, cx)).ok();
                    })
                    .color(color::destructive()),
                );
                let (environment_id, services, selected, page3) =
                    (environment_id.clone(), all_services.clone(), selected.clone(), page.clone());
                entries.push(Entry::item(Some(icon(Lucide::Copy)), "Duplicate", move |window, cx| {
                    let page = page3.clone();
                    let on_done: OnSaved = Rc::new(move |_, cx| {
                        page.update(cx, |p, cx| {
                            p.load(cx);
                            p.breadcrumb.update(cx, |b, cx| b.reload(cx));
                        })
                        .ok();
                    });
                    duplicate_project::open(environment_id.clone(), services.clone(), selected.clone(), on_done, window, cx)
                }));
            }
            let page4 = page.clone();
            entries.push(Entry::item(Some(icon(Lucide::FolderInput)), "Move", move |window, cx| {
                page4.update(cx, |p, cx| p.open_move(window, cx)).ok();
            }));
            entries
        })
        .into_any_element()
    }

    fn type_filter(&self, cx: &mut Context<Self>) -> Popover {
        let label = if self.selected_types.is_empty() {
            "Select types...".to_string()
        } else {
            format!("{} selected", self.selected_types.len())
        };
        let page = cx.entity().downgrade();
        let search = self.type_search.clone();
        Popover::new("type-filter")
            .anchor(Anchor::TopLeft)
            .trigger(
                Button::new("type-filter-trigger")
                    .variant(Variant::Outline)
                    .min_w(px(200.))
                    .justify_between()
                    .child(label)
                    .child(div().ml_2().opacity(0.5).child(icon(Lucide::ChevronsUpDown))),
            )
            .p_0()
            .w(px(200.))
            .content(move |_, _, cx| {
                let Some(page) = page.upgrade() else { return div() };
                let popover = cx.entity();
                let selected = page.read(cx).selected_types.clone();
                let query = search.read(cx).value().to_lowercase();
                let options: Vec<_> = SERVICE_TYPE_OPTIONS
                    .iter()
                    .filter(|(_, l)| l.to_lowercase().contains(&query))
                    .collect();
                let item = |id: ElementId| {
                    div()
                        .id(id)
                        .flex()
                        .items_center()
                        .px_2()
                        .py_1p5()
                        .rounded(radius::sm())
                        .text_sm()
                        .cursor_pointer()
                        .hover(|s| s.bg(color::secondary()))
                };
                let rows = options.iter().map(|(kind, label)| {
                    let kind = *kind;
                    let checked = selected.contains(&kind);
                    let (page, popover) = (page.clone(), popover.clone());
                    item(SharedString::from(format!("type-{}", kind.router())).into())
                        .on_click(move |_, window, cx| {
                            page.update(cx, |p, cx| {
                                if let Some(pos) = p.selected_types.iter().position(|k| *k == kind) {
                                    p.selected_types.remove(pos);
                                } else {
                                    p.selected_types.push(kind);
                                }
                                cx.notify();
                            });
                            popover.update(cx, |s, cx| s.dismiss(window, cx));
                        })
                        .child(div().mr_2().opacity(if checked { 1. } else { 0. }).child(icon(Lucide::Check)))
                        .child(div().mr_2().child(type_icon(kind, px(16.))))
                        .child(*label)
                });
                let clear = {
                    let (page, popover) = (page.clone(), popover.clone());
                    item("clear-types".into())
                        .border_t_1()
                        .border_color(color::border())
                        .on_click(move |_, window, cx| {
                            page.update(cx, |p, cx| {
                                p.selected_types.clear();
                                cx.notify();
                            });
                            popover.update(cx, |s, cx| s.dismiss(window, cx));
                        })
                        .child(div().mr_2().child(icon(Lucide::X)))
                        .child("Clear filters")
                };
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_3()
                            .border_b_1()
                            .border_color(color::border())
                            .child(icon(Lucide::Search).opacity(0.5))
                            .child(Input::new(&search).appearance(false).h_10().text_sm()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .p_1()
                            .when(options.is_empty(), |el| {
                                el.child(div().py_6().text_center().text_sm().child("No type found."))
                            })
                            .children(rows)
                            .child(clear),
                    )
            })
    }

    fn service_card(&self, ix: usize, service: &EnvService, cx: &mut Context<Self>) -> AnyElement {
        let is_selected = self.selected.contains(&service.id);
        let route = Route::Service {
            project_id: self.project_id.clone(),
            environment_id: self.environment_id.clone(),
            kind: service.kind,
            service_id: service.id.clone(),
            tab: None,
        };
        let group: SharedString = format!("service-card-{ix}").into();

        let kind_icon = match (service.kind, service.icon.as_deref().and_then(data_url_image)) {
            (ServiceKind::Application | ServiceKind::Compose, Some(image)) => img(image)
                .size_7()
                .object_fit(ObjectFit::Contain)
                .when(service.kind == ServiceKind::Compose, |i| i.rounded(radius::sm()))
                .into_any_element(),
            (ServiceKind::Application | ServiceKind::Compose | ServiceKind::Libsql, _) => type_icon(service.kind, px(24.)),
            (kind, _) => type_icon(kind, px(28.)),
        };

        let select_toggle = {
            let id = service.id.clone();
            div()
                .id(("service-select", ix))
                .absolute()
                .left(px(-12.))
                .bottom(px(-12.))
                .size_9()
                .rounded_full()
                .bg(color::background())
                .border_1()
                .border_color(color::border())
                .flex()
                .items_center()
                .justify_center()
                .when(!is_selected, |el| el.opacity(0.).group_hover(group.clone(), |s| s.opacity(1.)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.toggle_selected(&id, cx);
                }))
                .child(Checkbox::new(("service-checkbox", ix)).checked(is_selected))
        };

        let card = card::card()
            .id(("service-card", ix))
            .group(group.clone())
            .relative()
            .size_full()
            .cursor_pointer()
            .bg(transparent_black())
            .hover(|s| s.bg(color::border()))
            .on_click(move |_, window, cx| router::navigate(route.clone(), window, cx))
            .when(service.server_id.is_some(), |el| {
                el.child(
                    div()
                        .absolute()
                        .left(px(-4.))
                        .top(px(-8.))
                        .child(icon(Lucide::Server).text_color(color::muted_foreground())),
                )
            })
            .child(
                div()
                    .absolute()
                    .right(px(-4.))
                    .top(px(-8.))
                    .child(status_tooltip(("service-status", ix), service.status.as_deref(), px(14.))),
            )
            .child(select_toggle)
            // CardHeader + CardTitle
            .child(
                div().p_6().child(
                    div()
                        .flex()
                        .items_start()
                        .justify_between()
                        .gap_2()
                        .w_full()
                        .min_w_0()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .min_w_0()
                                .flex_1()
                                .child(div().text_base().font_weight(FontWeight::MEDIUM).child(service.name.clone()))
                                .when_some(service.description.clone().filter(|d| !d.is_empty()), |el, d| {
                                    el.child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(color::muted_foreground())
                                            .line_clamp(3)
                                            .child(d),
                                    )
                                }),
                        )
                        .child(div().flex_shrink_0().text_color(color::muted_foreground()).child(kind_icon)),
                ),
            )
            // CardFooter `mt-auto`
            .child(
                div()
                    .mt_auto()
                    .p_6()
                    .pt_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .text_sm()
                    .when_some(service.server_name.clone(), |el, name| {
                        el.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .mb_1()
                                .text_xs()
                                .text_color(color::muted_foreground())
                                .child(icon(Lucide::Server).size_3())
                                .child(div().truncate().child(name)),
                        )
                    })
                    .when_some(service.created_at, |el, date| {
                        el.child(date_tooltip(("service-created", ix), "Created", date))
                    }),
            );

        if service.kind == ServiceKind::Libsql {
            return card.into_any_element();
        }
        let page = cx.entity().downgrade();
        let svc = service.clone();
        card.context_menu(move |menu, _, _| {
            let action = |a: Action| {
                let (page, svc) = (page.clone(), svc.clone());
                move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                    page.update(cx, |p, cx| p.service_action(svc.clone(), a, cx)).ok();
                }
            };
            let colored = |glyph: fn() -> gpui_kit::component::Icon, label: &'static str, c: Hsla| {
                PopupMenuItem::element(move |_, _| {
                    div().flex().items_center().gap_2().text_color(c).child(glyph()).child(label)
                })
            };
            let (page2, svc2) = (page.clone(), svc.clone());
            menu.min_w(px(192.))
                .label(svc.name.clone())
                .separator()
                .item(PopupMenuItem::new("Start").icon(icon(Lucide::Play)).on_click(action(Action::Start)))
                .item(PopupMenuItem::new("Deploy").icon(icon(Lucide::RefreshCw)).on_click(action(Action::Deploy)))
                .item(colored(|| icon(Lucide::Ban), "Stop", color::orange_500()).on_click(action(Action::Stop)))
                .separator()
                .item(
                    colored(trash_2, "Delete", color::red_500()).on_click(move |_, window, cx| {
                        page2.update(cx, |p, cx| p.open_delete_service(svc2.clone(), window, cx)).ok();
                    }),
                )
        })
        .into_any_element()
    }

    fn body(&self, env: &EnvironmentOne, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let viewport = window.viewport_size();
        let width = f32::from(viewport.width);
        let filtered = self.filtered(env, cx);
        let count = self.selected.len();
        let partial = count > 0 && count < filtered.len();

        let select_all = {
            let ids: Vec<String> = filtered.iter().map(|s| s.id.clone()).collect();
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Checkbox::new("select-all")
                        .checked(count > 0)
                        .when(partial, |c| c.opacity(0.5))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            // `handleSelectAll`
                            if this.selected.len() == ids.len() {
                                this.selected.clear();
                            } else {
                                this.selected = ids.clone();
                            }
                            cx.notify();
                        })),
                )
                .child(div().text_sm().child(if count > 0 {
                    format!("Select All ({count}/{})", filtered.len())
                } else {
                    "Select All ".to_string()
                }))
        };

        let left = div()
            .flex()
            .items_center()
            .gap_4()
            .child(select_all)
            .child(self.bulk_menu(env, &filtered, cx));

        let search = div()
            .relative()
            .w_full()
            .when(width >= 1024., |el| el.flex_1())
            .child(Input::new(&self.search).h_10().pr_10())
            .child(
                div()
                    .absolute()
                    .right_3()
                    .top_0()
                    .bottom_0()
                    .flex()
                    .items_center()
                    .child(icon(Lucide::Search).text_color(color::muted_foreground())),
            );
        let right = div()
            .flex()
            .when(width >= 1024., |el| el.flex_row().items_center().gap_4())
            .when(width < 1024., |el| el.flex_col().gap_2())
            .child(search)
            .child(self.sort_select.clone())
            .child(self.type_filter(cx))
            .when(self.has_server_filter(env), |el| el.child(self.server_select.clone()));

        let toolbar = div()
            .flex()
            .gap_4()
            .when(width >= 1536., |el| el.flex_row().items_center().justify_between())
            .when(width < 1536., |el| el.flex_col())
            .child(left)
            .child(right);

        let empty = |glyph: Lucide, title: &'static str, subtitle: Option<&'static str>| {
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .w_full()
                .h(viewport.height * 0.7)
                .child(icon(glyph).size_8().text_color(color::muted_foreground()))
                .child(
                    div()
                        .text_center()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color::muted_foreground())
                        .child(title),
                )
                .when_some(subtitle, |el, s| el.child(div().text_sm().text_color(color::muted_foreground()).child(s)))
        };

        let content = if env.services.is_empty() {
            empty(Lucide::FolderInput, "No services added yet. Click on Create Service.", None)
        } else if filtered.is_empty() {
            empty(
                Lucide::Search,
                "No services found with the current filters",
                Some("Try adjusting your search or filters"),
            )
        } else {
            // `grid-cols-1 lg:grid-cols-2 xl:grid-cols-3`
            let cols = if width >= 1280. {
                3
            } else if width >= 1024. {
                2
            } else {
                1
            };
            let rows = filtered.chunks(cols).enumerate().map(|(r, chunk)| {
                let mut cells: Vec<AnyElement> = chunk
                    .iter()
                    .enumerate()
                    .map(|(c, s)| div().flex_1().min_w_0().child(self.service_card(r * cols + c, s, cx)).into_any_element())
                    .collect();
                while cells.len() < cols {
                    cells.push(div().flex_1().min_w_0().into_any_element());
                }
                div().flex().gap_5().children(cells)
            });
            div().flex().flex_col().gap_5().pb_10().w_full().children(rows.collect::<Vec<_>>())
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .px_6()
            .py_8()
            .border_t_1()
            .border_color(color::border())
            .min_h(viewport.height * 0.6)
            .child(toolbar)
            .child(div().flex().w_full().gap_8().child(content))
    }
}

impl Render for EnvironmentPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let content = match &self.data {
            Remote::Loading => div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .min_h(viewport.height * 0.6)
                .text_sm()
                .text_color(color::muted_foreground())
                .child("Loading...")
                .child(icon(Lucide::LoaderCircle).with_animation(
                    "environment-loading",
                    Animation::new(std::time::Duration::from_secs(1)).repeat(),
                    |i, delta| i.rotate(percentage(delta)),
                ))
                .into_any_element(),
            Remote::Failed(message) => div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .min_h(viewport.height * 0.6)
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color::muted_foreground())
                        .child(message.clone()),
                )
                .into_any_element(),
            Remote::Ready(env) => {
                let env = env.clone();
                card::page_shell(
                    div()
                        .flex()
                        .flex_col()
                        .child(self.header(&env, cx))
                        .child(self.body(&env, window, cx)),
                )
                .into_any_element()
            }
        };
        div()
            .id("environment-page")
            .flex()
            .flex_col()
            .w_full()
            .child(self.breadcrumb.clone())
            .child(div().w_full().child(content))
    }
}

#[cfg(test)]
mod tests {
    use super::sort_services;
    use chrono::{TimeZone, Utc};
    use dokploy_api::schema::ServiceKind;
    use dokploy_api::schema::environment::EnvService;

    fn svc(name: &str, deploy: Option<i64>) -> EnvService {
        EnvService {
            kind: ServiceKind::Application,
            id: name.into(),
            name: name.into(),
            description: None,
            created_at: None,
            status: None,
            server_id: None,
            server_name: None,
            icon: None,
            last_deploy: deploy.map(|d| Utc.timestamp_opt(d, 0).unwrap()),
        }
    }

    #[test]
    fn last_deploy_puts_undeployed_last() {
        let mut list = vec![svc("a", None), svc("b", Some(10)), svc("c", Some(20))];
        sort_services(&mut list, "lastDeploy-desc");
        assert_eq!(list.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["c", "b", "a"]);
        sort_services(&mut list, "lastDeploy-asc");
        assert_eq!(list.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["b", "c", "a"]);
        sort_services(&mut list, "name-desc");
        assert_eq!(list.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["c", "b", "a"]);
    }
}
