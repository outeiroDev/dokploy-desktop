//! ≈ `components/dashboard/sandbox/add-sandbox.tsx`: diálogo "New Sandbox".

use dokploy_api::routers::{sandbox, server, settings};
use dokploy_api::schema::{CreateSandbox, SandboxTemplate, ServerOption};
use gpui_kit::component::IndexPath;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::select::{Select, SelectState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::compat_sst::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::compat_sst::select::SelectOption as Opt;
use crate::components::compat_sst::sonner;
use crate::globals::{color, radius};
use crate::router::{self, Route};
use crate::utils::{api, session};

const DOKPLOY: &str = "dokploy";

#[derive(Clone, Copy, PartialEq)]
enum Source {
    Template,
    Image,
}

pub struct AddSandbox {
    name: Entity<InputState>,
    source: Source,
    template: Entity<SelectState<Vec<Opt>>>,
    image: Entity<InputState>,
    server: Entity<SelectState<Vec<Opt>>>,
    has_servers: bool,
    cpu: Entity<InputState>,
    memory: Entity<InputState>,
    timeout: Entity<InputState>,
    network: Entity<SelectState<Vec<Opt>>>,
    runtime: Entity<InputState>,
    env_vars: Entity<TextareaState>,
    errors: Vec<(&'static str, String)>,
    error: Option<String>,
    pending: bool,
}

/// Botón "Create Sandbox"; abre o diálogo co servidor do filtro preseleccionado.
pub fn button(server_id: Option<String>) -> Button {
    Button::new("create-sandbox")
        .on_click(move |_, window, cx| open(server_id.clone(), window, cx))
        .child(icon(Lucide::Plus))
        .child("Create Sandbox")
}

pub fn open(server_id: Option<String>, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| AddSandbox::new(server_id, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w(px(672.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(icon(Lucide::Box).size_5().text_color(color::muted_foreground()))
                            .child("New Sandbox"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child(
                                "An ephemeral, resource-limited container you can drive through the API. It is removed automatically when its timeout expires.",
                            ),
                    ),
            )
            .child(
                div()
                    .id("add-sandbox-scroll")
                    .max_h(window.viewport_size().height * 0.75)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}

impl AddSandbox {
    fn new(server_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = |cx: &mut Context<Self>, window: &mut Window, placeholder: &str, value: &str| {
            let (placeholder, value) = (placeholder.to_string(), value.to_string());
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(value))
        };
        let name = input(cx, window, "my-sandbox", "");
        let image = input(cx, window, "alpine:3.20", "");
        let cpu = input(cx, window, "", "1");
        let memory = input(cx, window, "", "512");
        let timeout = input(cx, window, "", "5");
        let runtime = input(cx, window, "runc (default)", "");
        let env_vars = cx.new(|cx| TextareaState::new(window, cx).placeholder("KEY=value\nOTHER=value"));
        let template = cx.new(|cx| SelectState::new(Vec::<Opt>::new(), None, window, cx));
        let server = cx.new(|cx| SelectState::new(Vec::<Opt>::new(), None, window, cx));
        let network = cx.new(|cx| {
            SelectState::new(
                vec![
                    Opt::new("Isolated (no network access)", "isolated"),
                    Opt::new("Internet access", "internet"),
                ],
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });

        // `sandbox.templates`, `server.withSSHKey`, `settings.getWebServerSettings`
        let request = api::call(cx, |c| async move {
            let templates = sandbox::templates(&c).await?;
            let servers = server::with_ssh_key_options(&c).await.unwrap_or_default();
            let remote_only = settings::get_web_server_settings(&c)
                .await
                .ok()
                .flatten()
                .is_some_and(|s| s.remote_servers_only);
            Ok((templates, servers, remote_only))
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok((templates, servers, remote_only)) = request.await {
                this.update_in(cx, |this, window, cx| {
                    this.loaded(templates, servers, remote_only, server_id, window, cx)
                })
                .ok();
            }
        })
        .detach();

        Self {
            name,
            source: Source::Template,
            template,
            image,
            server,
            has_servers: false,
            cpu,
            memory,
            timeout,
            network,
            runtime,
            env_vars,
            errors: Vec::new(),
            error: None,
            pending: false,
        }
    }

    fn loaded(
        &mut self,
        templates: Vec<SandboxTemplate>,
        servers: Vec<ServerOption>,
        remote_only: bool,
        server_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let templates: Vec<Opt> = templates
            .iter()
            .map(|t| Opt::new(format!("{} · {}", capitalize(&t.name), t.description), t.name.clone()))
            .collect();
        // `defaultValues.template: "python"`
        let python = templates.iter().position(|t| t.value_str() == "python");
        self.template.update(cx, |s, cx| {
            s.set_items(templates, window, cx);
            if let Some(ix) = python {
                s.set_selected_index(Some(IndexPath::default().row(ix)), window, cx);
            }
        });

        let is_cloud = session::session(cx).read(cx).is_cloud;
        let mut options = Vec::new();
        if !is_cloud && !remote_only {
            options.push(Opt::new("Dokploy Server", DOKPLOY));
        }
        options.extend(servers.iter().map(|s| Opt::new(s.name.clone(), s.server_id.clone())));
        let current = server_id.unwrap_or_else(|| DOKPLOY.into());
        let selected = options.iter().position(|o| o.value_str() == current);
        self.server.update(cx, |s, cx| {
            s.set_items(options, window, cx);
            s.set_selected_index(selected.map(|ix| IndexPath::default().row(ix)), window, cx);
        });
        self.has_servers = !servers.is_empty();
        cx.notify();
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = |i: &Entity<InputState>, cx: &App| i.read(cx).value().trim().to_string();
        let (name, image, runtime) = (text(&self.name, cx), text(&self.image, cx), text(&self.runtime, cx));
        let env_vars = self.env_vars.read(cx).value().trim().to_string();
        let cpu = text(&self.cpu, cx).parse::<f64>().ok();
        let memory = text(&self.memory, cx).parse::<i64>().ok();
        let timeout = text(&self.timeout, cx).parse::<f64>().ok();

        self.errors.clear();
        if name.chars().count() > 64 {
            self.errors.push(("name", "String must contain at most 64 character(s)".into()));
        }
        if self.source == Source::Image && image.is_empty() {
            self.errors.push(("image", "Image is required".into()));
        }
        if !cpu.is_some_and(|v| (0.1..=64.).contains(&v)) {
            self.errors.push(("cpu", "Number must be between 0.1 and 64".into()));
        }
        if !memory.is_some_and(|v| (64..=262_144).contains(&v)) {
            self.errors.push(("memoryMb", "Number must be between 64 and 262144".into()));
        }
        if !timeout.is_some_and(|v| (1.0..=1440.).contains(&v)) {
            self.errors.push(("timeoutMinutes", "Number must be between 1 and 1440".into()));
        }
        let valid_runtime = runtime.is_empty()
            || (runtime.len() <= 64
                && runtime.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
                && runtime.chars().all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c)));
        if !valid_runtime {
            self.errors.push(("runtime", "Invalid runtime name".into()));
        }
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }

        let server_id = self
            .server
            .read(cx)
            .selected_value()
            .cloned()
            .filter(|v| v != DOKPLOY);
        let input = CreateSandbox {
            name: (!name.is_empty()).then_some(name),
            template: (self.source == Source::Template)
                .then(|| self.template.read(cx).selected_value().cloned())
                .flatten(),
            image: (self.source == Source::Image).then_some(image),
            server_id,
            cpu: cpu.unwrap_or(1.),
            memory_mb: memory.unwrap_or(512),
            timeout_ms: (timeout.unwrap_or(5.) * 60_000.).round() as i64,
            network_mode: self.network.read(cx).selected_value().cloned().unwrap_or_else(|| "isolated".into()),
            env_vars: (!env_vars.is_empty()).then_some(env_vars),
            runtime: (!runtime.is_empty()).then_some(runtime),
        };
        self.pending = true;
        self.error = None;
        cx.notify();

        let request = api::call(cx, move |c| async move { sandbox::create(&c, &input).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(created) => {
                        sonner::success("Sandbox created", window, cx);
                        window.close_dialog(cx);
                        router::navigate(Route::Sandbox { sandbox_id: created.sandbox_id }, window, cx);
                    }
                    Err(err) => {
                        this.error = Some(err.to_string());
                        sonner::error("Error creating the sandbox", window, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn error_for(&self, key: &str) -> Option<String> {
        self.errors.iter().find(|(k, _)| *k == key).map(|(_, e)| e.clone())
    }

    fn field(&self, key: &'static str, label: Option<&'static str>, control: impl IntoElement, description: Option<&'static str>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .when_some(label, |el, l| el.child(div().text_sm().font_weight(FontWeight::MEDIUM).child(l)))
            .child(control)
            .when_some(description, |el, d| {
                el.child(div().text_sm().text_color(color::muted_foreground()).child(d))
            })
            .when_some(self.error_for(key), |el, e| {
                el.child(div().text_sm().text_color(color::destructive()).child(e))
            })
    }

    /// `<TabsList>` con "Template" / "Custom image".
    fn source_tabs(&self, cx: &mut Context<Self>) -> Div {
        let tab = |id: &'static str, label: &'static str, value: Source, cx: &mut Context<Self>| {
            let active = self.source == value;
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_center()
                .h_full()
                .px_2()
                .rounded(radius::md())
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .border_1()
                .border_color(transparent_black())
                .when(active, |el| {
                    el.bg(color::alpha(color::input(), 0.3))
                        .border_color(color::input())
                        .text_color(color::foreground())
                })
                .when(!active, |el| el.text_color(color::muted_foreground()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.source = value;
                    cx.notify();
                }))
                .child(label)
        };
        div()
            .flex()
            .items_center()
            .h_9()
            .w_auto()
            .p(px(3.))
            .rounded(radius::lg())
            .bg(color::muted())
            .child(tab("tab-template", "Template", Source::Template, cx))
            .child(tab("tab-image", "Custom image", Source::Image, cx))
    }
}

impl Render for AddSandbox {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let source_tabs = self.source_tabs(cx);
        div()
            .flex()
            .flex_col()
            .gap_4()
            .pr_1()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(self.field("name", Some("Name"), Input::new(&self.name), None))
            .child(self.field("source", Some("Image"), div().flex().child(source_tabs), None))
            .map(|el| match self.source {
                Source::Template => el.child(self.field(
                    "template",
                    None,
                    Select::new(&self.template).placeholder("Select a template"),
                    None,
                )),
                Source::Image => el.child(self.field(
                    "image",
                    None,
                    Input::new(&self.image),
                    Some("The image must contain a POSIX shell (sh) and tail."),
                )),
            })
            .when(self.has_servers, |el| {
                el.child(self.field(
                    "serverId",
                    Some("Server"),
                    Select::new(&self.server).placeholder("Select a server"),
                    None,
                ))
            })
            .child(
                div()
                    .flex()
                    .gap_4()
                    .child(div().flex_1().child(self.field("cpu", Some("CPU cores"), Input::new(&self.cpu), None)))
                    .child(div().flex_1().child(self.field("memoryMb", Some("Memory (MB)"), Input::new(&self.memory), None)))
                    .child(div().flex_1().child(self.field(
                        "timeoutMinutes",
                        Some("Timeout (minutes)"),
                        Input::new(&self.timeout),
                        None,
                    ))),
            )
            .child(self.field(
                "networkMode",
                Some("Network"),
                Select::new(&self.network),
                Some("Sandboxes are never attached to dokploy-network or any application network."),
            ))
            .child(self.field(
                "runtime",
                Some("Runtime"),
                Input::new(&self.runtime),
                Some("Optional Docker runtime, for example runsc (gVisor). It must be installed and registered on the server."),
            ))
            .child(self.field(
                "envVars",
                Some("Environment variables"),
                Textarea::new(&self.env_vars).h(px(80.)),
                None,
            ))
            .child(
                div().flex().justify_end().child(
                    Button::new("submit-sandbox")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child("Create"),
                ),
            )
    }
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}
