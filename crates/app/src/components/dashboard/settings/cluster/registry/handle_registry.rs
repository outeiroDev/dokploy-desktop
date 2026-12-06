//! ≈ `components/dashboard/settings/cluster/registry/handle-registry.tsx`: diálogo para
//! engadir ou editar un rexistro externo, co botón "Test Registry".

use std::collections::HashMap;
use std::sync::LazyLock;

use dokploy_api::routers::{registry, server};
use dokploy_api::schema::ServerOption;
use dokploy_api::schema::registry::RegistryInput;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use regex::Regex;

use crate::components::dashboard::settings::group_select::{Group, GroupSelect};
use crate::components::dashboard::shared::layout;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::{dialog, form, sonner};
use crate::utils::{Callback, api, session};

const REGISTRY_URL_ERROR: &str = "Invalid registry URL. Please enter only the hostname (e.g., example.com or registry.example.com). Do not include protocol (https://) or paths.";

/// `AddRegistrySchema.registryUrl`: baleiro, ou só hostname (sen protocolo nin ruta) e porto opcional.
pub fn valid_registry_url(value: &str) -> bool {
    static HOSTNAME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:\[[^\]]+\]|[a-zA-Z0-9](?:[a-zA-Z0-9._-]{0,253}[a-zA-Z0-9])?)(?::\d+)?$")
            .expect("regex válida")
    });
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || trimmed.contains('/') {
        return false;
    }
    HOSTNAME.is_match(trimmed)
}

pub struct HandleRegistry {
    registry_id: Option<String>,
    registry_name: Entity<InputState>,
    username: Entity<InputState>,
    password: Entity<InputState>,
    image_prefix: Entity<InputState>,
    registry_url: Entity<InputState>,
    server: Entity<GroupSelect>,
    /// `deployServers` + `buildServers`, para `selectedServer`.
    servers: Vec<ServerOption>,
    errors: HashMap<&'static str, SharedString>,
    /// `error?.message` da mutation ou do test.
    error: Option<SharedString>,
    submitting: bool,
    testing: bool,
    on_saved: Callback,
    _subscriptions: Vec<Subscription>,
}

/// `<HandleRegistry registryId? />`: abre o diálogo (con `registry_id` edita).
pub fn open(registry_id: Option<String>, on_saved: Callback, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| HandleRegistry::new(registry_id, on_saved, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        // `sm:max-w-2xl`
        dialog
            .w(px(672.))
            .title(dialog::header(
                "Add an external registry",
                Some("Fill in the following fields to add an external registry.".into()),
            ))
            .child(
                div()
                    .id("registry-form-scroll")
                    .max_h(window.viewport_size().height * 0.8)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}

impl HandleRegistry {
    fn new(registry_id: Option<String>, on_saved: Callback, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editing = registry_id.is_some();
        let password = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(if editing { "Leave blank to keep existing" } else { "Password" })
                .masked(true)
        });
        let server = cx.new(|_| GroupSelect::new("Select a server"));
        let session = session::session(cx);
        let subscriptions = vec![cx.observe(&server, |_, _, cx| cx.notify()), cx.observe(&session, |_, _, cx| cx.notify())];

        // `server.withSSHKey` + `server.buildServers`
        let request = api::call(cx, |c| async move {
            let deploy = server::with_ssh_key_options(&c).await.unwrap_or_default();
            let build = server::build_servers(&c).await.unwrap_or_default();
            Ok((deploy, build))
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok((deploy, build)) = request.await else { return };
            this.update(cx, |this, cx| {
                let items = |list: &[ServerOption]| {
                    list.iter().map(|s| (s.server_id.clone(), s.name.clone())).collect::<Vec<_>>()
                };
                let mut groups = Vec::new();
                if !deploy.is_empty() {
                    groups.push(Group::new(Some("Deploy Servers"), items(&deploy)));
                }
                if !build.is_empty() {
                    groups.push(Group::new(Some("Build Servers"), items(&build)));
                }
                groups.push(Group::new(None, [("none".to_string(), "None".to_string())]));
                this.server.update(cx, |s, cx| s.set_groups(groups, cx));
                this.servers = deploy.into_iter().chain(build).collect();
                cx.notify();
            })
            .ok();
        })
        .detach();

        // `registry.one` → `form.reset`
        if let Some(id) = registry_id.clone() {
            let request = api::call(cx, move |c| async move { registry::one(&c, &id).await });
            cx.spawn_in(window, async move |this, cx| {
                if let Ok(r) = request.await {
                    this.update_in(cx, |this, window, cx| {
                        form::set_value(&this.registry_name, r.registry_name, window, cx);
                        form::set_value(&this.username, r.username, window, cx);
                        form::set_value(&this.registry_url, r.registry_url, window, cx);
                        form::set_value(&this.image_prefix, r.image_prefix.unwrap_or_default(), window, cx);
                    })
                    .ok();
                }
            })
            .detach();
        }

        Self {
            registry_id,
            registry_name: form::input_state("Registry Name", window, cx),
            username: form::input_state("Username", window, cx),
            password,
            image_prefix: form::input_state("Image Prefix", window, cx),
            registry_url: form::input_state("aws_account_id.dkr.ecr.us-west-2.amazonaws.com", window, cx),
            server,
            servers: Vec::new(),
            errors: HashMap::new(),
            error: None,
            submitting: false,
            testing: false,
            on_saved,
            _subscriptions: subscriptions,
        }
    }

    fn input(&self, cx: &App) -> RegistryInput {
        let password = form::value(&self.password, cx);
        RegistryInput {
            registry_id: self.registry_id.clone(),
            registry_name: form::value(&self.registry_name, cx),
            username: form::value(&self.username, cx),
            password: (!password.is_empty()).then_some(password),
            registry_url: form::value(&self.registry_url, cx),
            registry_type: "cloud",
            image_prefix: form::value(&self.image_prefix, cx),
            server_id: self.server.read(cx).selected(),
        }
    }

    /// `AddRegistrySchema` (+ o `refine` do contrasinal ao crear).
    fn validate(&mut self, input: &RegistryInput) -> bool {
        self.errors.clear();
        if input.registry_name.is_empty() {
            self.errors.insert("registryName", "Registry name is required".into());
        }
        if input.username.is_empty() {
            self.errors.insert("username", "Username is required".into());
        }
        if !valid_registry_url(&input.registry_url) {
            self.errors.insert("registryUrl", REGISTRY_URL_ERROR.into());
        }
        if self.registry_id.is_none() && input.password.is_none() {
            self.errors.insert("password", "Password is required".into());
        }
        self.errors.is_empty()
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.submitting {
            return;
        }
        let input = self.input(cx);
        if !self.validate(&input) {
            cx.notify();
            return;
        }
        let editing = self.registry_id.is_some();
        self.submitting = true;
        self.error = None;
        cx.notify();

        let request = api::call(cx, move |c| async move {
            if editing {
                registry::update(&c, &input).await
            } else {
                registry::create(&c, &input).await
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.submitting = false;
                match result {
                    Ok(()) => {
                        (this.on_saved)(window, cx);
                        sonner::success(if editing { "Registry updated" } else { "Registry added" }, None, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        this.error = Some(api::error_message(&err).into());
                        sonner::error(
                            if editing { "Error updating a registry" } else { "Error adding a registry" },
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

    /// "Test Registry": con id e sen contrasinal proba o gardado (`testRegistryById`);
    /// se non, valida e proba as credenciais do formulario (`testRegistry`).
    fn test(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.testing {
            return;
        }
        let mut input = self.input(cx);
        // `Some(id)`: probar co contrasinal gardado.
        let by_id = match (&self.registry_id, input.password.is_some()) {
            (Some(id), false) => Some(id.clone()),
            (None, false) => {
                self.errors.insert("password", "Password is required".into());
                cx.notify();
                return;
            }
            (_, true) => {
                // Dokploy valida co nome "Dokploy Registry" (o nome non conta para o test).
                let name = std::mem::replace(&mut input.registry_name, "Dokploy Registry".into());
                if !self.validate(&input) {
                    cx.notify();
                    return;
                }
                input.registry_name = name;
                input.registry_id = None;
                None
            }
        };
        let request = api::call(cx, move |c| async move {
            match by_id {
                Some(id) => registry::test_registry_by_id(&c, &id, input.server_id.as_deref()).await,
                None => registry::test_registry(&c, &input).await,
            }
        });
        self.testing = true;
        self.error = None;
        cx.notify();

        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.testing = false;
                match result {
                    Ok(true) => {
                        sonner::success("Registry Tested Successfully", None, cx);
                    }
                    Ok(false) => {
                        sonner::error("Registry Test Failed", cx);
                    }
                    Err(err) => {
                        this.error = Some(api::error_message(&err).into());
                        sonner::error("Error testing the registry", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn error(&self, key: &str) -> Option<SharedString> {
        self.errors.get(key).cloned()
    }

    /// `FormDescription` do servidor: depende de `isCloud` e do servidor escollido.
    fn server_description(&self, is_cloud: bool, cx: &App) -> AnyElement {
        let value = self.server.read(cx).value().to_string();
        let selected = self.servers.iter().find(|s| s.server_id == value).filter(|_| value != "none");
        let text = match selected {
            Some(s) => layout::rich(&[
                ("Authentication will be performed on ", false),
                (&s.name, true),
                (". This registry will be available on this server.", false),
            ]),
            None if is_cloud => StyledText::new(
                "Select a server to authenticate with the registry. The authentication will be performed from the selected server.",
            ),
            None => StyledText::new(
                "Choose where to authenticate with the registry. By default, authentication occurs on the Dokploy server. Select a specific server to authenticate from that server instead.",
            ),
        };
        div()
            .text_sm()
            .text_color(crate::globals::color::muted_foreground())
            .child(text)
            .into_any_element()
    }
}

impl Render for HandleRegistry {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editing = self.registry_id.is_some();
        let is_cloud = session::session(cx).read(cx).is_cloud;
        let label = |text: &'static str| form::label(text);

        // `grid grid-cols-1 sm:grid-cols-2 gap-4`
        let row = |a: Div, b: Div| div().flex().gap_4().w_full().child(a.flex_1()).child(b.flex_1());

        let password = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(form::label(if editing { "Password (Optional)" } else { "Password" }))
            .when(editing, |el| {
                el.child(form::description(
                    "Leave blank to keep existing password. Enter new password to test or update it.",
                ))
            })
            .child(form::input(&self.password))
            .when_some(self.error("password"), |el, e| el.child(form::message(e)));

        div()
            .flex()
            .flex_col()
            .gap_4()
            .pr_1()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(row(
                form::field(label("Registry Name"), form::input(&self.registry_name), None, self.error("registryName")),
                form::field(label("Username"), form::input(&self.username), None, self.error("username")),
            ))
            .child(row(
                password,
                form::field(label("Image Prefix"), form::input(&self.image_prefix), None, None),
            ))
            .child(form::field_described(
                "Registry URL",
                "Enter only the hostname (e.g., aws_account_id.dkr.ecr.us-west-2.amazonaws.com).",
                form::input(&self.registry_url),
                self.error("registryUrl"),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .w_full()
                    .child(form::label(if is_cloud { "Server " } else { "Server (Optional)" }))
                    .child(self.server_description(is_cloud, cx))
                    .child(self.server.clone()),
            )
            // DialogFooter: `flex flex-row gap-2 justify-between`
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .justify_between()
                    .child(
                        Button::new("test-registry")
                            .variant(Variant::Secondary)
                            .loading(self.testing)
                            .on_click(cx.listener(|this, _, window, cx| this.test(window, cx)))
                            .child("Test Registry"),
                    )
                    .child(
                        Button::new("submit-registry")
                            .loading(self.submitting)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .child(if editing { "Update" } else { "Create" }),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::valid_registry_url;

    #[test]
    fn registry_url_like_dokploy() {
        assert!(valid_registry_url(""));
        assert!(valid_registry_url("registry.example.com"));
        assert!(valid_registry_url("example.com:5000"));
        assert!(valid_registry_url("[::1]:5000"));
        assert!(valid_registry_url("aws_account_id.dkr.ecr.us-west-2.amazonaws.com"));
        assert!(!valid_registry_url("https://example.com"));
        assert!(!valid_registry_url("example.com/path"));
        assert!(!valid_registry_url("-example.com"));
    }
}
