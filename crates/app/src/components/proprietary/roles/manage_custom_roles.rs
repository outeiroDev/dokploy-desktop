//! ≈ `components/proprietary/roles/manage-custom-roles.tsx` (`ManageCustomRoles`):
//! roles personalizados con permisos por recurso (Enterprise). Inclúe `HandleCustomRole`
//! (diálogo de crear/editar), `DefaultRoleSection`, `MembersBadge` e `PermissionEditor`.

use std::collections::HashMap;
use std::rc::Rc;

use dokploy_api::routers::organization;
use dokploy_api::routers::proprietary::custom_role::{self, RoleInput};
use dokploy_api::schema::organization::{CustomRole, Permissions, RoleMember};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button as KitButton, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::Sizable as _;
use gpui_kit::component::popover::Popover;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::form;
use crate::components::dashboard::settings::shell;
use crate::components::proprietary::enterprise_feature_gate::{self, LockedProps};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::select::{SelectOption, select};
use crate::components::ui::sonner;
use crate::components::ui::switch::switch;
use crate::globals::{color, radius};
use crate::utils::api::{self, Remote};
use crate::utils::session;

/// `RESOURCE_META`: etiqueta e descrición de cada recurso.
const RESOURCE_META: &[(&str, &str, &str)] = &[
    ("project", "Projects", "Manage project creation and deletion"),
    ("service", "Services", "Manage services (applications, databases, compose) within projects"),
    ("environment", "Environments", "Manage environment creation, viewing, and deletion"),
    ("docker", "Docker", "Access to Docker containers, images, and volumes management"),
    ("sshKeys", "SSH Keys", "Manage SSH key configurations for servers and repositories"),
    ("gitProviders", "Git Providers", "Access to Git providers (GitHub, GitLab, Bitbucket, Gitea)"),
    ("traefikFiles", "Traefik Files", "Access to the Traefik file system configuration"),
    ("api", "API / CLI", "Access to API keys and CLI usage"),
    ("volume", "Volumes", "Manage persistent volumes and mounts attached to services"),
    ("deployment", "Deployments", "Trigger, view, and cancel service deployments"),
    ("envVars", "Service Env Vars", "View and edit environment variables of services"),
    ("projectEnvVars", "Project Shared Env Vars", "View and edit shared environment variables at project level"),
    (
        "environmentEnvVars",
        "Environment Shared Env Vars",
        "View and edit shared environment variables at environment level",
    ),
    ("server", "Servers", "Manage remote servers and nodes"),
    ("registry", "Registries", "Manage Docker image registries"),
    ("certificate", "Certificates", "Manage SSL/TLS certificates"),
    ("backup", "Backups", "Manage database backups and restores"),
    ("volumeBackup", "Volume Backups", "Manage Docker volume backups and restores"),
    ("schedule", "Schedules", "Manage scheduled jobs (commands, deployments, scripts)"),
    ("domain", "Domains", "Manage custom domains assigned to services"),
    ("destination", "S3 Destinations", "Manage S3-compatible backup destinations (AWS, Cloudflare R2, etc.)"),
    ("notification", "Notifications", "Manage notification providers (Slack, Discord, Telegram, etc.)"),
    ("tag", "Tags", "Manage tags to organize and categorize projects"),
    ("member", "Users", "Manage organization members, invitations, and roles"),
    ("logs", "Logs", "View service and deployment logs"),
    ("monitoring", "Monitoring", "View server and service metrics (CPU, RAM, disk)"),
    ("auditLog", "Audit Logs", "View the audit log of actions performed in the organization"),
    (
        "vaultProvider",
        "Secrets Providers",
        "Manage external secret managers (HashiCorp Vault, AWS, Azure, Infisical, Doppler, Scaleway, Phase) and where their secrets can be referenced",
    ),
    (
        "dnsProvider",
        "DNS Providers",
        "Manage DNS providers (Cloudflare, AWS Route53) and create, update, or delete their DNS records",
    ),
    ("sandbox", "Sandboxes", "Create ephemeral sandbox containers, run commands and manage files inside them"),
    (
        "telemetryProvider",
        "Logs & Metrics",
        "Manage the providers (Grafana Loki, Prometheus, Datadog, New Relic, etc.) that container logs and metrics are shipped to",
    ),
    ("ai", "AI Settings", "Manage AI providers, models, and use AI features (log analysis, suggestions)"),
];

/// As accións que ten `ACTION_META` para cada recurso (só se usa a etiqueta). As que non
/// están (p.ex. `certificate.update`) amósanse co nome crú, coma en Dokploy.
const ACTION_META: &[(&str, &[&str])] = &[
    ("project", &["create", "delete"]),
    ("service", &["create", "read", "delete"]),
    ("environment", &["create", "read", "delete"]),
    ("docker", &["read"]),
    ("sshKeys", &["read", "create", "delete"]),
    ("gitProviders", &["read", "create", "delete"]),
    ("traefikFiles", &["read", "write"]),
    ("api", &["read"]),
    ("volume", &["read", "create", "delete"]),
    ("deployment", &["read", "create", "cancel"]),
    ("envVars", &["read", "write"]),
    ("projectEnvVars", &["read", "write"]),
    ("environmentEnvVars", &["read", "write"]),
    ("server", &["read", "create", "delete", "terminal"]),
    ("registry", &["read", "create", "delete"]),
    ("certificate", &["read", "create", "delete"]),
    ("backup", &["read", "create", "delete", "restore"]),
    ("volumeBackup", &["read", "create", "update", "delete", "restore"]),
    ("schedule", &["read", "create", "update", "delete"]),
    ("domain", &["read", "create", "delete"]),
    ("destination", &["read", "create", "delete"]),
    ("notification", &["read", "create", "delete"]),
    ("tag", &["read", "create", "update", "delete"]),
    ("member", &["read", "create", "update", "delete"]),
    ("logs", &["read"]),
    ("monitoring", &["read"]),
    ("auditLog", &["read"]),
    ("vaultProvider", &["read", "create", "update", "delete"]),
    ("dnsProvider", &["read", "create", "update", "delete"]),
    ("sandbox", &["read", "create", "delete"]),
    ("telemetryProvider", &["read", "create", "delete"]),
    ("ai", &["read", "create", "update", "delete"]),
];

/// `HIDDEN_RESOURCES`: internos de better-auth.
const HIDDEN_RESOURCES: [&str; 4] = ["organization", "invitation", "team", "ac"];

/// `ROLE_PRESETS`: nome, etiqueta, descrición e permisos.
type Preset = (&'static str, &'static str, &'static str, &'static [(&'static str, &'static [&'static str])]);

const ROLE_PRESETS: [Preset; 4] = [
    (
        "viewer",
        "Viewer",
        "Read-only access across all resources",
        &[
            ("service", &["read"]),
            ("environment", &["read"]),
            ("docker", &["read"]),
            ("sshKeys", &["read"]),
            ("gitProviders", &["read"]),
            ("traefikFiles", &["read"]),
            ("api", &["read"]),
            ("volume", &["read"]),
            ("deployment", &["read"]),
            ("envVars", &["read"]),
            ("projectEnvVars", &["read"]),
            ("environmentEnvVars", &["read"]),
            ("server", &["read"]),
            ("registry", &["read"]),
            ("certificate", &["read"]),
            ("backup", &["read"]),
            ("volumeBackup", &["read"]),
            ("schedule", &["read"]),
            ("domain", &["read"]),
            ("destination", &["read"]),
            ("notification", &["read"]),
            ("tag", &["read"]),
            ("member", &["read"]),
            ("logs", &["read"]),
            ("monitoring", &["read"]),
            ("auditLog", &["read"]),
        ],
    ),
    (
        "developer",
        "Developer",
        "Deploy services, manage env vars, domains, and view logs",
        &[
            ("project", &["create"]),
            ("service", &["create", "read"]),
            ("environment", &["create", "read"]),
            ("docker", &["read"]),
            ("gitProviders", &["read"]),
            ("api", &["read"]),
            ("volume", &["read", "create", "delete"]),
            ("deployment", &["read", "create", "cancel"]),
            ("envVars", &["read", "write"]),
            ("projectEnvVars", &["read"]),
            ("environmentEnvVars", &["read"]),
            ("domain", &["read", "create", "delete"]),
            ("schedule", &["read", "create", "update", "delete"]),
            ("logs", &["read"]),
            ("monitoring", &["read"]),
        ],
    ),
    (
        "deployer",
        "Deployer",
        "Trigger and manage deployments only",
        &[
            ("service", &["read"]),
            ("environment", &["read"]),
            ("deployment", &["read", "create", "cancel"]),
            ("logs", &["read"]),
            ("monitoring", &["read"]),
        ],
    ),
    (
        "devops",
        "DevOps",
        "Full infrastructure access: servers, registries, certs, backups, and deployments",
        &[
            ("project", &["create", "delete"]),
            ("service", &["create", "read", "delete"]),
            ("environment", &["create", "read", "delete"]),
            ("docker", &["read"]),
            ("sshKeys", &["read", "create", "delete"]),
            ("gitProviders", &["read", "create", "delete"]),
            ("traefikFiles", &["read", "write"]),
            ("api", &["read"]),
            ("volume", &["read", "create", "delete"]),
            ("deployment", &["read", "create", "cancel"]),
            ("envVars", &["read", "write"]),
            ("projectEnvVars", &["read", "write"]),
            ("environmentEnvVars", &["read", "write"]),
            ("server", &["read", "create", "delete", "terminal"]),
            ("registry", &["read", "create", "delete"]),
            ("certificate", &["read", "create", "delete"]),
            ("backup", &["read", "create", "delete", "restore"]),
            ("volumeBackup", &["read", "create", "update", "delete", "restore"]),
            ("schedule", &["read", "create", "update", "delete"]),
            ("domain", &["read", "create", "delete"]),
            ("destination", &["read", "create", "delete"]),
            ("notification", &["read", "create", "delete"]),
            ("tag", &["read", "create", "update", "delete"]),
            ("logs", &["read"]),
            ("monitoring", &["read"]),
            ("auditLog", &["read"]),
            ("ai", &["read", "create", "update", "delete"]),
        ],
    ),
];

fn preset_permissions(preset: &Preset) -> Permissions {
    Permissions(
        preset
            .3
            .iter()
            .map(|(r, a)| (r.to_string(), a.iter().map(|s| s.to_string()).collect()))
            .collect(),
    )
}

/// `RESOURCE_META[resource]?.label || resource`
pub fn resource_label(resource: &str) -> &str {
    RESOURCE_META.iter().find(|(r, _, _)| *r == resource).map_or(resource, |(_, l, _)| l)
}

fn resource_description(resource: &str) -> Option<&'static str> {
    RESOURCE_META.iter().find(|(r, _, _)| *r == resource).map(|(_, _, d)| *d)
}

/// `ACTION_META[resource]?.[action]?.label || action`
pub fn action_label(resource: &str, action: &str) -> String {
    let known = ACTION_META
        .iter()
        .any(|(r, actions)| *r == resource && actions.contains(&action));
    if !known {
        return action.to_string();
    }
    if (resource, action) == ("deployment", "create") {
        return "Deploy".into();
    }
    let mut chars = action.chars();
    chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
}

/// `createRoleSchema.roleName`
pub fn validate_role_name(name: &str) -> Option<&'static str> {
    if name.is_empty() {
        Some("Role name is required")
    } else if name.chars().count() > 50 {
        Some("Role name must be 50 characters or less")
    } else if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        Some("Only letters, numbers, hyphens, and underscores allowed")
    } else {
        None
    }
}

/// `allowedDomains`: unha por liña, sen espazos, en minúsculas, sen baleiras nin repetidas.
pub fn parse_allowed_domains(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for d in text.split('\n').map(|d| d.trim().to_lowercase()).filter(|d| !d.is_empty()) {
        if !out.contains(&d) {
            out.push(d);
        }
    }
    out
}

/// O `catch` de Dokploy: se a mensaxe é un array de zod (`[{ message }]`) colle a primeira.
pub fn zod_message(message: &str) -> String {
    serde_json::from_str::<serde_json::Value>(message)
        .ok()
        .and_then(|v| v.get(0)?.get("message")?.as_str().map(str::to_string))
        .unwrap_or_else(|| message.to_string())
}

/// `{n} resource(s) · {m} permission(s)`
pub fn role_summary(permissions: &Permissions) -> String {
    let total: usize = permissions.0.iter().map(|(_, a)| a.len()).sum();
    let enabled = permissions.0.iter().filter(|(_, a)| !a.is_empty()).count();
    format!(
        "{enabled} resource{} · {total} permission{}",
        if enabled != 1 { "s" } else { "" },
        if total != 1 { "s" } else { "" }
    )
}

type OnSuccess = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct ManageCustomRoles {
    roles: Remote<Vec<CustomRole>>,
    /// `selectedRole` do `DefaultRoleSection` (`None` = o actual).
    selected_default: Option<String>,
    saving_default: bool,
    members: HashMap<String, Entity<MembersList>>,
}

impl ManageCustomRoles {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            roles: Remote::Loading,
            selected_default: None,
            saving_default: false,
            members: HashMap::new(),
        };
        this.refetch(cx);
        this
    }

    fn refetch(&mut self, cx: &mut Context<Self>) {
        let request = api::call(cx, |c| async move { custom_role::all(&c).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.roles = result.into();
                // Os contadores cambian: a lista de membros vólvese pedir ao abrir.
                this.members.clear();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn on_success(cx: &mut Context<Self>) -> OnSuccess {
        let weak = cx.entity().downgrade();
        Rc::new(move |_, cx| {
            weak.update(cx, |this, cx| this.refetch(cx)).ok();
        })
    }

    fn delete(&mut self, role_name: String, cx: &mut Context<Self>) {
        let name = role_name.clone();
        let request = api::call(cx, move |c| async move { custom_role::remove(&c, &name).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| match result {
                Ok(()) => {
                    sonner::success(format!("Role \"{role_name}\" deleted"), None, cx);
                    this.refetch(cx);
                }
                Err(err) => {
                    sonner::error(zod_message(&shell::error_message(&err)), cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// `onSave` do `DefaultRoleSection`.
    fn save_default_role(&mut self, value: String, cx: &mut Context<Self>) {
        let Some(org) = session::session(cx).read(cx).organization.clone() else {
            return;
        };
        self.saving_default = true;
        cx.notify();
        let request = api::call(cx, move |c| async move {
            organization::update(&c, &org.id, &org.name, org.logo.as_deref(), Some(&value)).await?;
            organization::active(&c).await
        });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.saving_default = false;
                match result {
                    Ok(org) => {
                        sonner::success("Default role updated", None, cx);
                        this.selected_default = None;
                        // `utils.organization.active.invalidate()`
                        session::session(cx).update(cx, |s, cx| {
                            s.organization = org;
                            cx.notify();
                        });
                    }
                    Err(err) => {
                        sonner::error(shell::error_message(&err), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `DefaultRoleSection`: só para o owner.
    fn default_role_section(&self, custom_roles: &[CustomRole], cx: &mut Context<Self>) -> Option<Div> {
        let s = session::session(cx).read(cx);
        let is_owner = s.auth.as_ref().is_some_and(|a| a.role == "owner");
        let org = s.organization.as_ref()?;
        if !is_owner {
            return None;
        }
        let current = org.default_role.clone().unwrap_or_else(|| "member".into());
        let value = self.selected_default.clone().unwrap_or_else(|| current.clone());
        let mut options = vec![SelectOption::new("member", "Member"), SelectOption::new("admin", "Admin")];
        options.extend(custom_roles.iter().map(|r| SelectOption::new(r.role.clone(), r.role.clone())));
        let weak = cx.entity().downgrade();
        let save_value = value.clone();
        Some(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .p_4()
                .rounded(radius::lg())
                .border_1()
                .border_color(color::border())
                .bg(color::alpha(color::muted(), 0.2))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child("Default role for new members"))
                        .child(div().text_xs().text_color(color::muted_foreground()).child(
                            "Assigned automatically to users joining through SSO and preselected when creating invitations.",
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(select("default-role-select", px(160.), options, &value, move |v, _, cx| {
                            let v = v.to_string();
                            weak.update(cx, |this, cx| {
                                this.selected_default = Some(v);
                                cx.notify();
                            })
                            .ok();
                        }))
                        .child(
                            Button::new("save-default-role")
                                .size(Size::Sm)
                                .loading(self.saving_default)
                                .disabled(value == current)
                                .on_click(cx.listener(move |this, _, _, cx| this.save_default_role(save_value.clone(), cx)))
                                .child("Save"),
                        ),
                ),
        )
    }

    fn role_card(&mut self, role: &CustomRole, cx: &mut Context<Self>) -> Div {
        let enabled: Vec<&(String, Vec<String>)> = role.permissions.0.iter().filter(|(_, a)| !a.is_empty()).collect();
        let name = role.role.clone();
        let count = role.member_count;
        let members_badge = (count > 0).then(|| {
            let list = self
                .members
                .entry(name.clone())
                .or_insert_with(|| {
                    let n = name.clone();
                    cx.new(|_| MembersList { role_name: n, members: None })
                })
                .clone();
            members_badge(&name, count, list)
        });
        let on_success = Self::on_success(cx);
        let edit_role = role.clone();
        let weak = cx.entity().downgrade();
        let delete_name = name.clone();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .bg(color::alpha(color::muted(), 0.2))
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .min_w_0()
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .p_1p5()
                                    .rounded(radius::md())
                                    .bg(color::alpha(color::primary(), 0.1))
                                    .child(icon(Lucide::ShieldCheck).text_color(color::primary())),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).truncate().child(name.clone()))
                                            .children(members_badge),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(color::muted_foreground())
                                            .child(role_summary(&role.permissions)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap_1p5()
                            .child(
                                Button::new(SharedString::from(format!("edit-role-{name}")))
                                    .variant(Variant::Outline)
                                    .size(Size::Sm)
                                    .h_7()
                                    .text_xs()
                                    .on_click(move |_, window, cx| {
                                        HandleCustomRole::open(Some(edit_role.clone()), on_success.clone(), window, cx)
                                    })
                                    .child("Edit"),
                            )
                            .child(
                                Button::new(SharedString::from(format!("delete-role-{name}")))
                                    .variant(Variant::Ghost)
                                    .size(Size::IconSm)
                                    .size_7()
                                    .on_click(move |_, window, cx| {
                                        let (weak, role_name) = (weak.clone(), delete_name.clone());
                                        confirm_delete(&role_name.clone(), count, window, cx, move |_, cx| {
                                            weak.update(cx, |this, cx| this.delete(role_name.clone(), cx)).ok();
                                        });
                                    })
                                    .child(icon(Lucide::Trash).size_3p5().text_color(color::red_500())),
                            ),
                    ),
            )
            .when(!enabled.is_empty(), |el| {
                el.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1p5()
                        .pt_1()
                        .border_t_1()
                        .border_color(color::border())
                        .children(enabled.iter().map(|(resource, actions)| {
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .px_2()
                                .py_1()
                                .rounded(radius::md())
                                .border_1()
                                .border_color(color::border())
                                .bg(color::background())
                                .text_xs()
                                .child(div().font_weight(FontWeight::MEDIUM).child(resource_label(resource).to_string()))
                                .child(div().text_color(color::muted_foreground()).child("·"))
                                .child(
                                    div().text_color(color::muted_foreground()).child(
                                        actions.iter().map(|a| action_label(resource, a)).collect::<Vec<_>>().join(", "),
                                    ),
                                )
                        })),
                )
            })
    }

    /// `CustomRolesContent`
    fn content(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let roles = match &self.roles {
            Remote::Loading => return shell::loading(px(150.)).into_any_element(),
            Remote::Failed(e) => return alert_block(AlertType::Error, e.clone()).into_any_element(),
            Remote::Ready(roles) => roles.clone(),
        };
        let on_success = Self::on_success(cx);
        let cards: Vec<Div> = roles.iter().map(|r| self.role_card(r, cx)).collect();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .children(self.default_role_section(&roles, cx))
            .child(
                div().flex().justify_end().child(
                    Button::new("create-custom-role")
                        .size(Size::Sm)
                        .on_click(move |_, window, cx| HandleCustomRole::open(None, on_success.clone(), window, cx))
                        .child(icon(Lucide::Plus))
                        .child("Create Role"),
                ),
            )
            .child(if roles.is_empty() {
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .min_h(px(150.))
                    .py_8()
                    .text_center()
                    .child(
                        div()
                            .p_4()
                            .rounded_full()
                            .bg(color::muted())
                            .child(icon(Lucide::ShieldCheck).size_7().text_color(color::muted_foreground())),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child("No custom roles yet"))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(color::muted_foreground())
                                    .child("Create a role to define fine-grained access for your team members."),
                            ),
                    )
            } else {
                div().flex().flex_col().gap_3().children(cards)
            })
            .into_any_element()
    }
}

/// `DialogAction` de borrar: con membros asignados avisa e deixa "Confirm" desactivado.
fn confirm_delete(
    role_name: &str,
    member_count: usize,
    window: &mut Window,
    cx: &mut App,
    on_confirm: impl Fn(&mut Window, &mut App) + 'static,
) {
    let on_confirm = Rc::new(on_confirm);
    let role_name = role_name.to_string();
    window.open_alert_dialog(cx, move |alert, _, _| {
        let on_confirm = on_confirm.clone();
        let description = div()
            .flex()
            .flex_col()
            .gap_3()
            .when(member_count > 0, |el| {
                el.child(alert_block(
                    AlertType::Error,
                    format!(
                        "{member_count} member{} currently assigned to this role. Reassign them before deleting.",
                        if member_count != 1 { "s are" } else { " is" }
                    ),
                ))
            })
            .child(format!(
                "Are you sure you want to delete the \"{role_name}\" role? This action cannot be undone."
            ));
        let alert = alert.confirm().title("Delete Role").description(description);
        if member_count > 0 {
            // `disabled` no `AlertDialogAction`: "Confirm" non fai nada.
            alert.footer(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("delete-role-cancel")
                            .variant(Variant::Outline)
                            .on_click(|_, window, cx| window.close_dialog(cx))
                            .child("Cancel"),
                    )
                    .child(Button::new("delete-role-confirm").variant(Variant::Destructive).disabled(true).child("Confirm")),
            )
        } else {
            alert
                .ok_text("Confirm")
                .ok_variant(gpui_kit::component::button::ButtonVariant::Danger)
                .on_ok(move |_, window, cx| {
                    on_confirm(window, cx);
                    true
                })
        }
    });
}

/// `MembersBadge`: o contador abre un popover cos membros (`membersByRole`, ao abrir).
fn members_badge(role_name: &str, count: usize, list: Entity<MembersList>) -> impl IntoElement {
    Popover::new(SharedString::from(format!("members-{role_name}")))
        .anchor(Anchor::TopLeft)
        .trigger(
            KitButton::new(SharedString::from(format!("members-trigger-{role_name}")))
                .ghost()
                .xsmall()
                .rounded_full()
                .bg(color::muted())
                .text_color(color::muted_foreground())
                .child(div().flex().items_center().gap_1().text_xs().child(icon(Lucide::Users).size_3()).child(count.to_string())),
        )
        .content(move |_, _, _| list.clone())
}

pub struct MembersList {
    role_name: String,
    /// `None` antes de pedila; `Some(Loading)` mentres chega.
    members: Option<Remote<Vec<RoleMember>>>,
}

impl Render for MembersList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // `enabled: open`: pídese a primeira vez que se pinta o popover.
        if self.members.is_none() {
            self.members = Some(Remote::Loading);
            let name = self.role_name.clone();
            let request = api::call(cx, move |c| async move { custom_role::members_by_role(&c, &name).await });
            cx.spawn(async move |this, cx| {
                let result = request.await;
                this.update(cx, |this, cx| {
                    this.members = Some(result.into());
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        let body = match &self.members {
            Some(Remote::Ready(members)) if !members.is_empty() => div()
                .flex()
                .flex_col()
                .gap_1()
                .children(members.iter().map(|m| {
                    let full_name = [m.first_name.as_deref(), m.last_name.as_deref()]
                        .into_iter()
                        .flatten()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" ");
                    let initial = m
                        .first_name
                        .as_deref()
                        .and_then(|s| s.chars().next())
                        .or_else(|| m.email.as_deref().and_then(|s| s.chars().next()))
                        .map_or("?".to_string(), |c| c.to_uppercase().to_string());
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_1p5()
                        .rounded(radius::md())
                        .hover(|s| s.bg(color::alpha(color::muted(), 0.5)))
                        .child(
                            div()
                                .flex()
                                .flex_shrink_0()
                                .size_6()
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .bg(color::alpha(color::primary(), 0.1))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(color::primary())
                                .child(initial),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .when(!full_name.is_empty(), |el| {
                                    el.child(div().text_xs().font_weight(FontWeight::MEDIUM).truncate().child(full_name))
                                })
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(color::muted_foreground())
                                        .truncate()
                                        .child(m.email.clone().unwrap_or_default()),
                                ),
                        )
                })),
            Some(Remote::Ready(_)) | Some(Remote::Failed(_)) => div()
                .px_1()
                .py_2()
                .text_xs()
                .text_color(color::muted_foreground())
                .child("No members found."),
            _ => div()
                .flex()
                .justify_center()
                .py_4()
                .child(icon(Lucide::LoaderCircle).text_color(color::muted_foreground())),
        };
        div()
            .w_64()
            .p_2()
            .child(
                div()
                    .mb_2()
                    .px_1()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(color::muted_foreground())
                    .child("Assigned members"),
            )
            .child(body)
    }
}

impl Render for ManageCustomRoles {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = self.content(cx);
        shell::settings_card(
            shell::max_w_5xl(),
            div()
                .flex()
                .flex_col()
                .child(shell::header(
                    Lucide::ShieldCheck,
                    "Custom Roles",
                    "Create and manage custom roles with fine-grained permissions",
                ))
                // `CardContent className="px-3 sm:px-6 border-t pt-6"`
                .child(
                    div().px_6().pt_6().pb_6().border_t_1().border_color(color::border()).child(enterprise_feature_gate::gate_session(
                        "custom-roles-license",
                        LockedProps {
                            title: "Custom Roles",
                            description: "Custom roles with fine-grained permissions are part of Dokploy Enterprise. Add a valid license to create and assign custom roles.",
                            cta_label: "Go to License",
                        },
                        content,
                        cx,
                    )),
                ),
        )
    }
}

/// `HandleCustomRole`: diálogo de crear ou editar un rol.
pub struct HandleCustomRole {
    /// O nome orixinal ao editar.
    role_name: Option<String>,
    name: Entity<InputState>,
    name_error: Option<&'static str>,
    permissions: Permissions,
    statements: Option<Permissions>,
    domains: Entity<TextareaState>,
    require_https: bool,
    domains_open: bool,
    pending: bool,
    on_success: OnSuccess,
    _subs: Vec<Subscription>,
}

impl HandleCustomRole {
    pub fn open(role: Option<CustomRole>, on_success: OnSuccess, window: &mut Window, cx: &mut App) {
        let is_edit = role.is_some();
        let view = cx.new(|cx| Self::new(role, on_success, window, cx));
        let name = view.read(cx).name.clone();
        window.defer(cx, move |window, cx| name.update(cx, |s, cx| s.focus(window, cx)));
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .w(px(1024.))
                .title(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .text_lg()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(if is_edit { "Edit Role" } else { "Create Custom Role" }),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::NORMAL)
                                .text_color(color::muted_foreground())
                                .child(if is_edit {
                                    "Update permissions for this role"
                                } else {
                                    "Define a new role with specific permissions"
                                }),
                        ),
                )
                .child(view.clone())
        });
    }

    fn new(role: Option<CustomRole>, on_success: OnSuccess, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = form::input_state("e.g. developer, viewer, deployer", window, cx);
        let domains = cx.new(|cx| TextareaState::new(window, cx).placeholder("*.lab.example.com").rows(3));
        if let Some(r) = &role {
            form::set_input(&name, r.role.clone(), window, cx);
            let text = r.allowed_domains.join("\n");
            domains.update(cx, |s, cx| s.set_value(text, window, cx));
        }
        let subs = vec![
            cx.subscribe(&domains, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        let request = api::call(cx, |c| async move { custom_role::get_statements(&c).await });
        cx.spawn(async move |this, cx| {
            if let Ok(statements) = request.await {
                this.update(cx, |this, cx| {
                    this.statements = Some(statements);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
        Self {
            role_name: role.as_ref().map(|r| r.role.clone()),
            name,
            name_error: None,
            permissions: role.as_ref().map(|r| r.permissions.clone()).unwrap_or_default(),
            statements: None,
            require_https: role.as_ref().is_some_and(|r| r.require_https),
            domains_open: role.as_ref().is_some_and(|r| !r.allowed_domains.is_empty()),
            domains,
            pending: false,
            on_success,
            _subs: subs,
        }
    }

    fn allowed_domains(&self, cx: &App) -> Vec<String> {
        parse_allowed_domains(&self.domains.read(cx).value())
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let role_name = self.name.read(cx).value().to_string();
        self.name_error = validate_role_name(&role_name);
        if self.name_error.is_some() {
            cx.notify();
            return;
        }
        let allowed_domains = self.allowed_domains(cx);
        let require_https = !allowed_domains.is_empty() && self.require_https;
        let original = self.role_name.clone();
        let is_edit = original.is_some();
        let input = match &original {
            Some(original) => RoleInput {
                role_name: original.clone(),
                new_role_name: (&role_name != original).then(|| role_name.clone()),
                permissions: self.permissions.clone(),
                allowed_domains,
                require_https,
            },
            None => RoleInput {
                role_name: role_name.clone(),
                new_role_name: None,
                permissions: self.permissions.clone(),
                allowed_domains,
                require_https,
            },
        };
        let shown = input.new_role_name.clone().unwrap_or_else(|| input.role_name.clone());
        self.pending = true;
        cx.notify();
        let request = api::call(cx, move |c| async move {
            if is_edit { custom_role::update(&c, &input).await } else { custom_role::create(&c, &input).await }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success(
                            format!("Role \"{shown}\" {}", if is_edit { "updated" } else { "created" }),
                            None,
                            cx,
                        );
                        if is_edit {
                            // O diálogo segue aberto: o nome novo pasa a ser o orixinal.
                            this.role_name = Some(shown.clone());
                        } else {
                            window.close_dialog(cx);
                        }
                        (this.on_success)(window, cx);
                    }
                    Err(err) => {
                    sonner::error(zod_message(&shell::error_message(&err)), cx);
                }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn presets(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let cols = if width >= 640. { 4 } else { 2 };
        let cards: Vec<Stateful<Div>> = ROLE_PRESETS
            .iter()
            .map(|preset| {
                let (name, label, description, _) = *preset;
                div()
                    .id(SharedString::from(format!("preset-{name}")))
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_3()
                    .rounded(radius::lg())
                    .border_1()
                    .border_color(color::border())
                    .cursor_pointer()
                    .hover(|s| s.bg(color::alpha(color::muted(), 0.5)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        form::set_input(&this.name, name, window, cx);
                        this.permissions = preset_permissions(preset);
                        this.name_error = None;
                        cx.notify();
                    }))
                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(label))
                    .child(div().text_xs().text_color(color::muted_foreground()).child(description))
            })
            .collect();
        let mut rows = Vec::new();
        let mut it = cards.into_iter().peekable();
        while it.peek().is_some() {
            rows.push(div().flex().gap_2().children(it.by_ref().take(cols)));
        }
        div()
            .flex()
            .flex_col()
            .gap_2()
            .mt_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child(icon(Lucide::Sparkles).size_3p5().text_color(color::muted_foreground()))
                    .child("Start from a preset"),
            )
            .child(div().flex().flex_col().gap_2().children(rows))
    }

    fn domain_restrictions(&self, cx: &mut Context<Self>) -> Div {
        let allowed = self.allowed_domains(cx);
        let has = !allowed.is_empty();
        let muted = color::muted_foreground();
        div()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .child(
                div()
                    .id("toggle-domain-restrictions")
                    .flex()
                    .w_full()
                    .items_center()
                    .gap_2()
                    .p_4()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.domains_open = !this.domains_open;
                        cx.notify();
                    }))
                    .child(
                        icon(if self.domains_open { Lucide::ChevronDown } else { Lucide::ChevronRight }).text_color(muted),
                    )
                    .child(icon(Lucide::Globe).text_color(muted))
                    .child("Domain restrictions")
                    .when(has, |el| {
                        el.child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::NORMAL)
                                .text_color(muted)
                                .child(format!("({})", allowed.len())),
                        )
                    }),
            )
            .when(self.domains_open, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .px_4()
                        .pb_4()
                        .child(
                            div().flex().flex_col().gap_1().child(form::label("Allowed domains")).child(
                                div().text_xs().text_color(muted).child(
                                    "Members can only use one-level subdomains under these wildcards (e.g. *.lab.example.com allows app.lab.example.com). One per line. Leave empty for no restriction.",
                                ),
                            ),
                        )
                        .child(
                            Textarea::new(&self.domains)
                                .min_h(px(80.))
                                .font_family("monospace")
                                .text_sm()
                                .rounded(radius::lg())
                                .border_color(color::input())
                                .bg(color::alpha(color::input(), 0.3)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_4()
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(form::label("Require HTTPS"))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(muted)
                                                .child("Domains created by these members must have HTTPS enabled."),
                                        ),
                                )
                                .child(switch(
                                    "require-https",
                                    has && self.require_https,
                                    !has,
                                    cx.listener(|this, _, _, cx| {
                                        this.require_https = !this.require_https;
                                        cx.notify();
                                    }),
                                )),
                        )
                        .when(has, |el| {
                            el.child(div().text_xs().text_color(muted).child(
                                "Traefik labels inside compose files are not validated. Roles with allowed domains cannot write Traefik files, use the server terminal or set Traefik labels.",
                            ))
                        }),
                )
            })
    }

    /// `PermissionEditor`
    fn permission_editor(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let resources: Vec<(String, Vec<String>)> = self
            .statements
            .as_ref()
            .map(|s| s.0.iter().filter(|(r, _)| !HIDDEN_RESOURCES.contains(&r.as_str())).cloned().collect())
            .unwrap_or_default();
        let cols = if width >= 1024. {
            3
        } else if width >= 640. {
            2
        } else {
            1
        };
        let cards: Vec<Div> = resources
            .into_iter()
            .map(|(resource, actions)| {
                let rows = actions.into_iter().map(|action| {
                    let checked = self.permissions.has(&resource, &action);
                    let (r, a) = (resource.clone(), action.clone());
                    let (r2, a2) = (resource.clone(), action.clone());
                    div()
                        .id(SharedString::from(format!("perm-{resource}-{action}")))
                        .flex()
                        .items_center()
                        .gap_3()
                        .p_2()
                        .rounded(radius::md())
                        .border_1()
                        .border_color(color::border())
                        .cursor_pointer()
                        .hover(|s| s.bg(color::alpha(color::muted(), 0.5)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.permissions.toggle(&r, &a);
                            cx.notify();
                        }))
                        .child(switch(
                            SharedString::from(format!("perm-switch-{resource}-{action}")),
                            checked,
                            false,
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.permissions.toggle(&r2, &a2);
                                cx.notify();
                            }),
                        ))
                        .child(div().text_xs().font_weight(FontWeight::MEDIUM).child(action_label(&resource, &action)))
                });
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_3()
                    .rounded(radius::lg())
                    .border_1()
                    .border_color(color::border())
                    .child(
                        div()
                            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(resource_label(&resource).to_string()))
                            .when_some(resource_description(&resource), |el, d| {
                                el.child(div().text_xs().text_color(color::muted_foreground()).child(d))
                            }),
                    )
                    .child(div().flex().flex_col().gap_2().children(rows))
            })
            .collect();
        let mut grid_rows = Vec::new();
        let mut it = cards.into_iter().peekable();
        while it.peek().is_some() {
            let row: Vec<Div> = it.by_ref().take(cols).map(|c| c.flex_1().min_w_0()).collect();
            let missing = cols - row.len();
            grid_rows.push(
                div()
                    .flex()
                    .items_start()
                    .gap_3()
                    .children(row)
                    .children((0..missing).map(|_| div().flex_1().min_w_0())),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_3()
            .mt_4()
            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child("Permissions"))
            .child(div().flex().flex_col().gap_3().children(grid_rows))
    }
}

impl Render for HandleCustomRole {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // O diálogo é `sm:max-w-5xl`: as columnas dependen do ancho da xanela, coma os `sm:`/`lg:`.
        let width = f32::from(window.viewport_size().width);
        let is_edit = self.role_name.is_some();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                form::item()
                    .child(form::label("Role Name"))
                    .child(form::text_input(&self.name))
                    .when_some(self.name_error, |el, e| el.child(form::message(e))),
            )
            .when(!is_edit, |el| el.child(self.presets(width, cx)))
            .child(div().mt_2().child(self.domain_restrictions(cx)))
            .child(self.permission_editor(width, cx))
            .child(
                div().flex().justify_end().pt_2().child(
                    Button::new("submit-custom-role")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child(if is_edit { "Save Changes" } else { "Create Role" }),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use dokploy_api::schema::organization::Permissions;

    use super::{
        RESOURCE_META, ROLE_PRESETS, action_label, parse_allowed_domains, preset_permissions, resource_label, role_summary,
        validate_role_name, zod_message,
    };

    #[test]
    fn role_names_like_zod() {
        assert_eq!(validate_role_name("dev-ops_1"), None);
        assert_eq!(validate_role_name(""), Some("Role name is required"));
        assert!(validate_role_name("has space").is_some());
        assert!(validate_role_name(&"a".repeat(51)).is_some());
    }

    #[test]
    fn domains_are_trimmed_lowercased_and_unique() {
        assert_eq!(
            parse_allowed_domains(" *.Lab.example.com\n\n*.lab.example.com\n*.b.io "),
            vec!["*.lab.example.com".to_string(), "*.b.io".to_string()]
        );
    }

    #[test]
    fn labels_follow_action_meta() {
        assert_eq!(action_label("deployment", "create"), "Deploy");
        assert_eq!(action_label("service", "read"), "Read");
        // `certificate.update` non está en `ACTION_META`.
        assert_eq!(action_label("certificate", "update"), "update");
        assert_eq!(resource_label("sshKeys"), "SSH Keys");
        assert_eq!(resource_label("unknown"), "unknown");
    }

    #[test]
    fn summary_and_zod_message() {
        let p = Permissions(vec![("service".into(), vec!["read".into(), "create".into()]), ("docker".into(), vec![])]);
        assert_eq!(role_summary(&p), "1 resource · 2 permissions");
        assert_eq!(zod_message(r#"[{"message":"Too long"}]"#), "Too long");
        assert_eq!(zod_message("plain"), "plain");
    }

    #[test]
    fn presets_cover_known_resources() {
        for preset in &ROLE_PRESETS {
            for (resource, _) in preset_permissions(preset).0 {
                assert!(RESOURCE_META.iter().any(|(r, _, _)| *r == resource), "{resource}");
            }
        }
    }
}
