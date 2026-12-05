//! ≈ `components/dashboard/settings/users/add-permissions.tsx` (`AddUserPermissions`):
//! capacidades (`canCreateProjects`...) e a que proxectos, ambientes, servizos, git
//! providers e servidores pode acceder un membro (`user.assignPermissions`).
//!
//! `gitProvider.allForPermissions` chámase aquí directamente porque o router `git-provider`
//! aínda non está en `dokploy_api` (o porta outra rama).

use std::collections::HashMap;

use dokploy_api::routers::{project, server, user};
use dokploy_api::schema::organization::{
    EnvironmentForPermissions, GitProviderForPermissions, ProjectForPermissions, ServerForPermissions,
};
use dokploy_api::schema::overview::parse_date;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::Value;

use crate::components::dashboard::settings::shell;
use crate::components::dashboard::shared::form;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{sonner, switch};
use crate::globals::{color, radius};
use crate::router::{self, Route, Settings};
use crate::utils::{api, session};

/// `Services` de `extractServices`.
#[derive(Clone, Debug, PartialEq)]
pub struct Service {
    pub id: String,
    pub name: String,
    /// `application`, `compose`, `postgres`...
    pub kind: &'static str,
    created_at: i64,
}

/// (clave na resposta, tipo, campo do id) na orde en que `extractServices` os xunta.
const SERVICE_LISTS: [(&str, &str, &str); 8] = [
    ("applications", "application", "applicationId"),
    ("mysql", "mysql", "mysqlId"),
    ("redis", "redis", "redisId"),
    ("mongo", "mongo", "mongoId"),
    ("postgres", "postgres", "postgresId"),
    ("mariadb", "mariadb", "mariadbId"),
    ("compose", "compose", "composeId"),
    ("libsql", "libsql", "libsqlId"),
];

/// `extractServices(environment)`: todos os servizos do ambiente, os máis novos primeiro.
pub fn extract_services(services: &HashMap<String, Value>) -> Vec<Service> {
    let mut list: Vec<Service> = SERVICE_LISTS
        .iter()
        .flat_map(|(key, kind, id_field)| {
            services
                .get(*key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(move |item| {
                    Some(Service {
                        id: item.get(*id_field)?.as_str()?.to_string(),
                        name: item.get("name").and_then(Value::as_str).unwrap_or_default().to_string(),
                        kind,
                        created_at: item
                            .get("createdAt")
                            .and_then(Value::as_str)
                            .and_then(parse_date)
                            .map_or(0, |d| d.timestamp_millis()),
                    })
                })
        })
        .collect();
    list.sort_by_key(|s| std::cmp::Reverse(s.created_at));
    list
}

fn env_services(env: &EnvironmentForPermissions) -> Vec<Service> {
    extract_services(&env.services)
}

/// Engade ou quita `id` da lista.
fn toggle(list: &mut Vec<String>, id: &str, checked: bool) {
    if checked {
        if !list.iter().any(|v| v == id) {
            list.push(id.to_string());
        }
    } else {
        list.retain(|v| v != id);
    }
}

/// Os `onCheckedChange` dos checkbox de proxecto, ambiente e servizo (en cascada).
#[derive(Clone)]
enum Check {
    Project(String),
    Environment { project_id: String, environment_id: String },
    Service { project_id: String, environment_id: String, service_id: String },
}

pub struct AddUserPermissions {
    user_id: String,
    is_custom_role: bool,
    values: user::AssignPermissions,
    projects: Option<Vec<ProjectForPermissions>>,
    git_providers: Vec<GitProviderForPermissions>,
    servers: Vec<ServerForPermissions>,
    error: Option<SharedString>,
    pending: bool,
}

/// `<DropdownMenuItem>Add Permissions</DropdownMenuItem>` abre isto.
pub fn open(user_id: String, role: String, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| AddUserPermissions::new(user_id, role, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(896.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Permissions"))
                    .child(form::description("Add or remove permissions")),
            )
            .child(view.clone())
    });
}

impl AddUserPermissions {
    fn new(user_id: String, role: String, cx: &mut Context<Self>) -> Self {
        let is_custom_role = !role.is_empty() && !["owner", "admin", "member"].contains(&role.as_str());
        let licensed = session::session(cx).read(cx).have_valid_license;

        // `api.user.one`: o que xa ten (form.reset).
        let id = user_id.clone();
        let one = api::call(cx, move |c| async move { user::one(&c, &id).await });
        cx.spawn(async move |this, cx| {
            if let Ok(p) = one.await {
                this.update(cx, |this, cx| {
                    let id = this.values.id.clone();
                    this.values = user::AssignPermissions {
                        id,
                        accessed_projects: p.accessed_projects,
                        accessed_environments: p.accessed_environments,
                        accessed_services: p.accessed_services,
                        accessed_git_providers: p.accessed_git_providers,
                        accessed_servers: p.accessed_servers,
                        can_create_projects: p.can_create_projects,
                        can_create_services: p.can_create_services,
                        can_delete_projects: p.can_delete_projects,
                        can_delete_services: p.can_delete_services,
                        can_delete_environments: p.can_delete_environments,
                        can_access_to_traefik_files: p.can_access_to_traefik_files,
                        can_access_to_docker: p.can_access_to_docker,
                        can_access_to_api: p.can_access_to_api,
                        can_access_to_ssh_keys: p.can_access_to_ssh_keys,
                        can_access_to_git_providers: p.can_access_to_git_providers,
                        can_create_environments: p.can_create_environments,
                    };
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();

        let projects = api::call(cx, |c| async move { project::all_for_permissions(&c).await });
        cx.spawn(async move |this, cx| {
            let list = projects.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                this.projects = Some(list);
                cx.notify();
            })
            .ok();
        })
        .detach();

        if licensed {
            let providers = api::call(cx, |c| async move {
                c.query::<Vec<GitProviderForPermissions>>("gitProvider.allForPermissions").await
            });
            let servers = api::call(cx, |c| async move { server::all_for_permissions(&c).await });
            cx.spawn(async move |this, cx| {
                let (providers, servers) = (providers.await.unwrap_or_default(), servers.await.unwrap_or_default());
                this.update(cx, |this, cx| {
                    this.git_providers = providers;
                    this.servers = servers;
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }

        Self {
            values: user::AssignPermissions {
                id: user_id.clone(),
                ..Default::default()
            },
            user_id,
            is_custom_role,
            projects: None,
            git_providers: Vec::new(),
            servers: Vec::new(),
            error: None,
            pending: false,
        }
    }

    fn check(&mut self, check: Check, checked: bool, cx: &mut Context<Self>) {
        let projects = self.projects.clone().unwrap_or_default();
        let v = &mut self.values;
        match check {
            Check::Project(project_id) => {
                toggle(&mut v.accessed_projects, &project_id, checked);
                if !checked {
                    // Quita tamén os ambientes e servizos do proxecto.
                    if let Some(p) = projects.iter().find(|p| p.project_id == project_id) {
                        for env in &p.environments {
                            v.accessed_environments.retain(|e| *e != env.environment_id);
                            for s in env_services(env) {
                                v.accessed_services.retain(|id| *id != s.id);
                            }
                        }
                    }
                }
            }
            Check::Environment { project_id, environment_id } => {
                toggle(&mut v.accessed_environments, &environment_id, checked);
                if checked {
                    toggle(&mut v.accessed_projects, &project_id, true);
                } else if let Some(env) = projects
                    .iter()
                    .flat_map(|p| &p.environments)
                    .find(|e| e.environment_id == environment_id)
                {
                    for s in env_services(env) {
                        v.accessed_services.retain(|id| *id != s.id);
                    }
                }
            }
            Check::Service { project_id, environment_id, service_id } => {
                toggle(&mut v.accessed_services, &service_id, checked);
                if checked {
                    toggle(&mut v.accessed_environments, &environment_id, true);
                    toggle(&mut v.accessed_projects, &project_id, true);
                }
            }
        }
        cx.notify();
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let input = self.values.clone();
        self.pending = true;
        self.error = None;
        cx.notify();
        let request = api::call(cx, move |c| async move { user::assign_permissions(&c, &input).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Permissions updated", None, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        this.error = Some(shell::error_message(&err).into());
                        sonner::error("Error updating the permissions", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `FormItem className="flex flex-row items-center justify-between rounded-lg border p-3 shadow-xs"`
    fn switch_item(
        &self,
        id: &'static str,
        label: &'static str,
        description: &'static str,
        get: fn(&user::AssignPermissions) -> bool,
        set: fn(&mut user::AssignPermissions, bool),
        cx: &mut Context<Self>,
    ) -> Div {
        let checked = get(&self.values);
        div()
            .flex()
            .flex_row()
            .flex_1()
            .min_w_0()
            .items_center()
            .justify_between()
            .gap_2()
            .p_3()
            .border_1()
            .border_color(color::border())
            .rounded(radius::lg())
            .shadow_xs()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(form::label(label))
                    .child(form::description(description)),
            )
            .child(switch::switch(
                id,
                checked,
                false,
                cx.listener(move |this, _, _, cx| {
                    set(&mut this.values, !checked);
                    cx.notify();
                }),
            ))
    }

    fn projects_tree(&self, cx: &mut Context<Self>) -> Div {
        let projects = self.projects.clone().unwrap_or_default();
        let v = &self.values;
        let list = projects.into_iter().map(|project| {
            let pid = project.project_id.clone();
            let environments = project.environments.iter().map(|env| {
                let services = env_services(env);
                let count = services.len();
                let (p, e) = (pid.clone(), env.environment_id.clone());
                let service_rows = services.into_iter().map(|s| {
                    let check = Check::Service {
                        project_id: p.clone(),
                        environment_id: e.clone(),
                        service_id: s.id.clone(),
                    };
                    let dot = match s.kind {
                        "application" => color::green_500(),
                        "compose" => rgb(0xad46ff).into(),
                        _ => color::orange_500(),
                    };
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .child(
                            Checkbox::new(SharedString::from(format!("service-{}", s.id)))
                                .checked(v.accessed_services.contains(&s.id))
                                .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                                    this.check(check.clone(), *checked, cx)
                                })),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().size_1p5().rounded_full().bg(dot))
                                .child(div().text_sm().text_color(color::muted_foreground()).child(s.name.clone()))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(color::alpha(color::muted_foreground(), 0.7))
                                        .child(format!("({})", s.kind)),
                                ),
                        )
                });
                let env_check = Check::Environment {
                    project_id: pid.clone(),
                    environment_id: env.environment_id.clone(),
                };
                div()
                    .flex()
                    .flex_col()
                    .border_l_2()
                    .border_color(color::muted())
                    .pl_4()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .mb_2()
                            .child(
                                Checkbox::new(SharedString::from(format!("env-{}", env.environment_id)))
                                    .checked(v.accessed_environments.contains(&env.environment_id))
                                    .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                                        this.check(env_check.clone(), *checked, cx)
                                    })),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().size_2().rounded_full().bg(color::blue_500()))
                                    .child(form::label(env.name.clone()))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(color::muted_foreground())
                                            .child(format!("({count} services)")),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .ml_4()
                            .gap_2()
                            .when(count == 0, |el| {
                                el.child(div().text_xs().text_color(color::muted_foreground()).child("No services found"))
                            })
                            .children(service_rows),
                    )
            });
            let project_check = Check::Project(pid.clone());
            div()
                .flex()
                .flex_col()
                .items_start()
                .p_4()
                .border_1()
                .border_color(color::border())
                .rounded(radius::lg())
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_4()
                        .items_center()
                        .w_full()
                        .child(
                            Checkbox::new(SharedString::from(format!("project-{pid}")))
                                .checked(v.accessed_projects.contains(&pid))
                                .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                                    this.check(project_check.clone(), *checked, cx)
                                })),
                        )
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(color::primary())
                                .child(project.name.clone()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .ml_6()
                        .mt_3()
                        .w_full()
                        .gap_3()
                        .when(project.environments.is_empty(), |el| {
                            el.child(div().text_sm().text_color(color::muted_foreground()).child("No environments found"))
                        })
                        .children(environments),
                )
        });
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .mb_4()
                    .child(div().text_base().font_weight(FontWeight::MEDIUM).child("Projects"))
                    .child(form::description("Select the Projects that the user can access"))
                    .when(self.projects.as_ref().is_some_and(Vec::is_empty), |el| {
                        el.child(form::description("No projects found"))
                    }),
            )
            .child(div().flex().flex_col().gap_4().children(list))
    }

    /// `EnterpriseFeatureLocked` (`components/proprietary/enterprise-feature-gate.tsx`).
    fn enterprise_locked(id: &'static str, description: &'static str) -> Div {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .p_6()
            .border_1()
            .border_dashed()
            .border_color(color::border())
            .rounded(radius::xl())
            .text_center()
            .child(
                div()
                    .p_4()
                    .rounded_full()
                    .bg(color::muted())
                    .child(icon(Lucide::Lock).size_8().text_color(color::muted_foreground())),
            )
            .child(div().text_lg().font_weight(FontWeight::MEDIUM).child("Enterprise feature"))
            .child(div().max_w(px(384.)).child(form::description(description)))
            .child(
                Button::new(id)
                    .variant(Variant::Secondary)
                    .on_click(|_, window, cx| router::navigate(Route::Settings(Settings::License), window, cx))
                    .child("Go to License"),
            )
    }

    /// Lista de checkbox de git providers ou servidores (`rounded-lg border p-3`).
    fn check_list(
        title: &'static str,
        description: &'static str,
        empty: &'static str,
        rows: Vec<AnyElement>,
    ) -> Div {
        let is_empty = rows.is_empty();
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .mb_4()
                    .child(div().text_base().font_weight(FontWeight::MEDIUM).child(title))
                    .child(form::description(description))
                    .when(is_empty, |el| el.child(form::description(empty))),
            )
            .child(div().flex().flex_col().gap_2().children(rows))
    }
}

/// Fila dun checkbox con etiqueta e detalle (`flex items-center space-x-3 rounded-lg border p-3`).
fn check_row(id: SharedString, checked: bool, label: String, detail: Vec<String>, on_click: impl Fn(&bool, &mut Window, &mut App) + 'static) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .p_3()
        .border_1()
        .border_color(color::border())
        .rounded(radius::lg())
        .child(Checkbox::new(id).checked(checked).on_click(on_click))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().text_sm().child(label))
                .children(detail.into_iter().map(|d| div().text_xs().text_color(color::muted_foreground()).child(d))),
        )
        .into_any_element()
}

impl Render for AddUserPermissions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let licensed = session::session(cx).read(cx).have_valid_license;
        type Get = fn(&user::AssignPermissions) -> bool;
        type Set = fn(&mut user::AssignPermissions, bool);
        let switches: [(&'static str, &'static str, &'static str, Get, Set); 11] = [
            ("can-create-projects", "Create Projects", "Allow the user to create projects", |v| v.can_create_projects, |v, b| v.can_create_projects = b),
            ("can-delete-projects", "Delete Projects", "Allow the user to delete projects", |v| v.can_delete_projects, |v, b| v.can_delete_projects = b),
            ("can-create-services", "Create Services", "Allow the user to create services", |v| v.can_create_services, |v, b| v.can_create_services = b),
            ("can-delete-services", "Delete Services", "Allow the user to delete services", |v| v.can_delete_services, |v, b| v.can_delete_services = b),
            ("can-create-environments", "Create Environments", "Allow the user to create environments", |v| v.can_create_environments, |v, b| v.can_create_environments = b),
            ("can-delete-environments", "Delete Environments", "Allow the user to delete environments", |v| v.can_delete_environments, |v, b| v.can_delete_environments = b),
            ("can-access-traefik", "Access to Traefik Files", "Allow the user to access to the Traefik Tab Files", |v| v.can_access_to_traefik_files, |v, b| v.can_access_to_traefik_files = b),
            ("can-access-docker", "Access to Docker", "Allow the user to access to the Docker Tab", |v| v.can_access_to_docker, |v, b| v.can_access_to_docker = b),
            ("can-access-api", "Access to API/CLI", "Allow the user to access to the API/CLI", |v| v.can_access_to_api, |v, b| v.can_access_to_api = b),
            ("can-access-ssh", "Access to SSH Keys", "Allow to users to access to the SSH Keys section", |v| v.can_access_to_ssh_keys, |v, b| v.can_access_to_ssh_keys = b),
            ("can-access-git", "Access to Git Providers", "Allow to users to access to the Git Providers section", |v| v.can_access_to_git_providers, |v, b| v.can_access_to_git_providers = b),
        ];

        // `grid grid-cols-1 md:grid-cols-2 gap-4`
        let capabilities = if self.is_custom_role {
            div()
                .p_3()
                .border_1()
                .border_color(color::border())
                .rounded(radius::lg())
                .bg(color::alpha(color::muted(), 0.5))
                .text_sm()
                .text_color(color::muted_foreground())
                .child("This user has a custom role assigned. Capabilities are defined by the role. You can still manage which projects, environments, and services they can access below.")
        } else {
            let items: Vec<Div> = switches
                .iter()
                .map(|(id, label, desc, get, set)| self.switch_item(id, label, desc, *get, *set, cx))
                .collect();
            let mut grid = div().flex().flex_col().gap_4();
            let mut iter = items.into_iter();
            while let Some(a) = iter.next() {
                let b = iter.next();
                grid = grid.child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_4()
                        .child(a)
                        .child(b.unwrap_or_else(|| div().flex_1())),
                );
            }
            grid
        };

        let git_providers = if licensed {
            let rows = self
                .git_providers
                .iter()
                .map(|p| {
                    let id = p.git_provider_id.clone();
                    check_row(
                        format!("git-provider-{id}").into(),
                        self.values.accessed_git_providers.contains(&id),
                        p.name.clone(),
                        vec![format!("({})", p.provider_type.clone().unwrap_or_default())],
                        cx.listener(move |this, checked: &bool, _, cx| {
                            toggle(&mut this.values.accessed_git_providers, &id, *checked);
                            cx.notify();
                        }),
                    )
                })
                .collect();
            Self::check_list(
                "Git Providers",
                "Select the Git Providers that the user can access",
                "No git providers found",
                rows,
            )
        } else {
            Self::enterprise_locked(
                "license-git-providers",
                "Assign specific Git Providers to users with an Enterprise license.",
            )
        };

        let servers = if licensed {
            let rows = self
                .servers
                .iter()
                .map(|s| {
                    let id = s.server_id.clone();
                    check_row(
                        format!("server-{id}").into(),
                        self.values.accessed_servers.contains(&id),
                        s.name.clone(),
                        vec![
                            format!("({})", s.ip_address.clone().unwrap_or_default()),
                            s.server_type.clone().unwrap_or_default(),
                        ],
                        cx.listener(move |this, checked: &bool, _, cx| {
                            toggle(&mut this.values.accessed_servers, &id, *checked);
                            cx.notify();
                        }),
                    )
                })
                .collect();
            Self::check_list("Servers", "Select the Servers that the user can access", "No servers found", rows)
        } else {
            Self::enterprise_locked("license-servers", "Assign specific Servers to users with an Enterprise license.")
        };

        div()
            .id(SharedString::from(format!("permissions-{}", self.user_id)))
            .flex()
            .flex_col()
            .gap_4()
            .max_h(px(620.))
            .overflow_y_scroll()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(capabilities)
            .child(self.projects_tree(cx))
            .child(git_providers)
            .child(servers)
            .child(
                div().flex().justify_end().child(
                    Button::new("update-permissions")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child("Update"),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use serde_json::json;

    use super::extract_services;

    #[test]
    fn services_newest_first() {
        let mut env = HashMap::new();
        env.insert(
            "applications".to_string(),
            json!([{ "applicationId": "a1", "name": "web", "createdAt": "2026-01-01T00:00:00.000Z" }]),
        );
        env.insert(
            "postgres".to_string(),
            json!([{ "postgresId": "p1", "name": "db", "createdAt": "2026-02-01T00:00:00.000Z" }]),
        );
        let list = extract_services(&env);
        assert_eq!(list.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["p1", "a1"]);
        assert_eq!(list[0].kind, "postgres");
    }
}
