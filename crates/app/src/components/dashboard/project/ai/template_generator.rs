//! ≈ `ai/template-generator.tsx`: diálogo "AI Assistant" co stepper e o pé Back/Next/Create.

use dokploy_api::routers::ai::{
    self, AiSettings, ConfigFile, DeploySuggestion, EnvVariable, Suggestion, SuggestionDomain,
};
use dokploy_api::schema::ServerOption;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{EditorState, InputEvent, InputState, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::project::form::{self, FormSelect, FormSelectEvent, HasServerChoice, SelectOption, ServerChoice};
use crate::components::dashboard::projects::handle_project::OnSaved;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::sonner;
use crate::globals::color;
use crate::utils::api;

/// `defineStepper(...)`
pub const STEPS: [&str; 3] = ["Describe your needs", "Choose a Variant", "Review and Finalize"];

pub enum SuggestState {
    Idle,
    Pending,
    Failed(SharedString),
}

/// Fila editable de variables (`name`, `value`).
pub struct EnvRow {
    pub name: Entity<InputState>,
    pub value: Entity<InputState>,
}

/// Fila editable de dominios (`host`, `port`, `serviceName`).
pub struct DomainRow {
    pub host: Entity<InputState>,
    pub port: Entity<InputState>,
    pub service: Entity<InputState>,
}

/// Variante escollida, cos campos editables do paso 2.
pub struct Variant2 {
    pub base: Suggestion,
    pub compose: Entity<EditorState>,
    pub envs: Vec<EnvRow>,
    pub domains: Vec<DomainRow>,
    pub config_files: Vec<(String, Entity<EditorState>)>,
}

pub struct TemplateGenerator {
    pub(super) environment_id: String,
    pub(super) step: usize,
    pub(super) ai_settings: Option<Vec<AiSettings>>,
    pub(super) provider: Entity<FormSelect>,
    pub(super) user_input: Entity<TextareaState>,
    pub(super) server: Entity<FormSelect>,
    pub(super) servers: Vec<ServerOption>,
    pub(super) has_servers: bool,
    pub(super) suggestions: Vec<Suggestion>,
    pub(super) suggest_state: SuggestState,
    pub(super) details: Option<Variant2>,
    /// Seccións abertas do acordeón do paso 2 (`type="single" collapsible`).
    pub(super) open_section: Option<&'static str>,
    pending: bool,
    on_created: OnSaved,
    _subs: Vec<Subscription>,
}

/// `DialogContent className="sm:max-w-4xl"`
pub fn open(environment_id: String, on_created: OnSaved, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| TemplateGenerator::new(environment_id, on_created, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w(px(896.))
            .title(form::dialog_title("AI Assistant", Some("Create a custom template based on your needs")))
            .child(
                div()
                    .id("ai-assistant-scroll")
                    .max_h(window.viewport_size().height * 0.75)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}

impl HasServerChoice for TemplateGenerator {
    fn set_servers(&mut self, servers: Vec<ServerOption>, _show_local: bool, cx: &mut Context<Self>) {
        self.has_servers = !servers.is_empty();
        self.servers = servers;
        cx.notify();
    }
}

impl TemplateGenerator {
    fn new(environment_id: String, on_created: OnSaved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let provider = cx.new(|_| FormSelect::new("Select an AI provider"));
        let user_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Describe the type of template you need, its purpose, and any specific features you'd like to include.")
                .rows(4)
        });
        let server = ServerChoice::load(false, window, cx);
        let subs = vec![
            cx.subscribe(&provider, |_, _, _: &FormSelectEvent, cx| cx.notify()),
            cx.subscribe(&user_input, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        // `ai.getAll`
        let request = api::call(cx, |c| async move { ai::get_all(&c).await });
        cx.spawn(async move |this, cx| {
            let settings = request.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                let options = settings
                    .iter()
                    .map(|a| SelectOption::new(a.ai_id.clone(), format!("{} ({})", a.name, a.model)))
                    .collect();
                this.provider.update(cx, |s, cx| s.set_options(options, cx));
                this.ai_settings = Some(settings);
                cx.notify();
            })
            .ok();
        })
        .detach();
        Self {
            environment_id,
            step: 0,
            ai_settings: None,
            provider,
            user_input,
            server,
            servers: Vec::new(),
            has_servers: false,
            suggestions: Vec::new(),
            suggest_state: SuggestState::Idle,
            details: None,
            open_section: None,
            pending: false,
            on_created,
            _subs: subs,
        }
    }

    pub(super) fn ai_id(&self, cx: &App) -> String {
        self.provider.read(cx).value().to_string()
    }

    /// `templateInfo.server` (nome para a revisión).
    pub(super) fn server_name(&self, cx: &App) -> Option<String> {
        let id = form::server_id(&self.server, cx)?;
        self.servers.iter().find(|s| s.server_id == id).map(|s| s.name.clone())
    }

    /// `isDisabled()`
    fn next_disabled(&self, cx: &App) -> bool {
        match self.step {
            0 => self.ai_id(cx).is_empty() || self.user_input.read(cx).value().is_empty(),
            1 => self.details.is_none(),
            _ => false,
        }
    }

    /// `api.ai.suggest` ao entrar no paso 2 sen suxestións.
    pub(super) fn suggest(&mut self, cx: &mut Context<Self>) {
        if !self.suggestions.is_empty() {
            return;
        }
        self.suggest_state = SuggestState::Pending;
        cx.notify();
        let ai_id = self.ai_id(cx);
        let input = self.user_input.read(cx).value().to_string();
        let server_id = form::server_id(&self.server, cx).unwrap_or_default();
        let request = api::call(cx, move |c| async move { ai::suggest(&c, &ai_id, &input, &server_id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(list) => {
                        this.suggestions = list;
                        this.suggest_state = SuggestState::Idle;
                    }
                    Err(err) => {
                        let message = form::error_message(&err);
                        sonner::error("Error generating suggestions", cx);
                        this.suggest_state = SuggestState::Failed(message.into());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Escolle unha variante e crea os campos editables.
    pub(super) fn select_variant(&mut self, suggestion: Suggestion, window: &mut Window, cx: &mut Context<Self>) {
        let editor = |value: &str, language: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            let value = value.to_string();
            cx.new(|cx| {
                let mut state = EditorState::new(window, cx).language(language);
                state.set_value(value, window, cx);
                state
            })
        };
        let compose = editor(&suggestion.docker_compose, "yaml", window, cx);
        let envs = suggestion
            .env_variables
            .iter()
            .map(|e| self.env_row(e, window, cx))
            .collect();
        let domains = suggestion
            .domains
            .iter()
            .map(|d| self.domain_row(d, window, cx))
            .collect();
        let config_files = suggestion
            .config_files
            .iter()
            .flatten()
            .map(|f| (f.file_path.clone(), editor(&f.content, "yaml", window, cx)))
            .collect();
        self.details = Some(Variant2 {
            base: suggestion,
            compose,
            envs,
            domains,
            config_files,
        });
        cx.notify();
    }

    pub(super) fn env_row(&self, env: &EnvVariable, window: &mut Window, cx: &mut Context<Self>) -> EnvRow {
        let (name, value) = (env.name.clone(), env.value.clone());
        EnvRow {
            name: cx.new(|cx| InputState::new(window, cx).placeholder("Variable Name").default_value(name)),
            value: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("Variable Value")
                    .masked(true)
                    .default_value(value)
            }),
        }
    }

    pub(super) fn domain_row(&self, d: &SuggestionDomain, window: &mut Window, cx: &mut Context<Self>) -> DomainRow {
        let (host, port, service) = (d.host.clone(), d.port.to_string(), d.service_name.clone());
        DomainRow {
            host: cx.new(|cx| InputState::new(window, cx).placeholder("Domain Host").default_value(host)),
            port: cx.new(|cx| InputState::new(window, cx).placeholder("Port").default_value(port)),
            service: cx.new(|cx| InputState::new(window, cx).placeholder("Service Name").default_value(service)),
        }
    }

    /// `templateInfo.details` cos valores editados.
    pub(super) fn current_details(&self, cx: &App) -> Option<Suggestion> {
        let v = self.details.as_ref()?;
        let text = |i: &Entity<InputState>| i.read(cx).value().to_string();
        Some(Suggestion {
            docker_compose: v.compose.read(cx).value().to_string(),
            env_variables: v
                .envs
                .iter()
                .map(|r| EnvVariable {
                    name: text(&r.name),
                    value: text(&r.value),
                })
                .collect(),
            domains: v
                .domains
                .iter()
                .map(|r| SuggestionDomain {
                    host: text(&r.host),
                    port: text(&r.port).trim().parse().unwrap_or(0),
                    service_name: text(&r.service),
                })
                .collect(),
            config_files: Some(
                v.config_files
                    .iter()
                    .map(|(path, editor)| ConfigFile {
                        file_path: path.clone(),
                        content: editor.read(cx).value().to_string(),
                    })
                    .collect(),
            ),
            ..v.base.clone()
        })
    }

    fn back(&mut self, cx: &mut Context<Self>) {
        if self.step == 1 && self.details.is_some() {
            self.details = None;
        } else if self.step > 0 {
            self.step -= 1;
        }
        cx.notify();
    }

    fn next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.step == 0 {
            self.suggestions.clear();
            self.details = None;
        }
        if self.step == STEPS.len() - 1 {
            self.create(window, cx);
            return;
        }
        self.step += 1;
        if self.step == 1 {
            self.suggest(cx);
        }
        cx.notify();
    }

    /// `onSubmit`: `ai.deploy`.
    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(details) = self.current_details(cx) else { return };
        if self.pending {
            return;
        }
        let input = DeploySuggestion {
            environment_id: self.environment_id.clone(),
            id: details.id,
            name: details.name,
            description: details.short_description,
            docker_compose: details.docker_compose,
            env_variables: details
                .env_variables
                .iter()
                .map(|e| format!("{}={}", e.name, e.value))
                .collect::<Vec<_>>()
                .join("\n"),
            domains: details.domains,
            server_id: form::server_id(&self.server, cx),
            config_files: details.config_files.unwrap_or_default(),
        };
        self.pending = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { ai::deploy(&c, &input).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(skipped) => {
                        sonner::success("Compose Created", None, cx);
                        if !skipped.is_empty() {
                            sonner::error("Some template domains were not created", cx);
                        }
                        window.close_dialog(cx);
                        (this.on_created)(window, cx);
                    }
                    Err(_) => {
                        sonner::error("Error creating the compose", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `<nav>` cos tres pasos e os separadores.
    fn stepper(&self) -> Div {
        let mut items: Vec<AnyElement> = Vec::new();
        for (i, title) in STEPS.iter().enumerate() {
            let reached = i <= self.step;
            items.push(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size_10()
                            .rounded_full()
                            .border_2()
                            .border_color(color::border())
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .when(reached, |el| el.bg(color::secondary()))
                            .child((i + 1).to_string()),
                    )
                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(*title))
                    .into_any_element(),
            );
            if i < STEPS.len() - 1 {
                items.push(
                    div()
                        .flex_1()
                        .h_px()
                        .bg(if i < self.step { color::primary() } else { color::muted() })
                        .into_any_element(),
                );
            }
        }
        div().my_4().flex().items_center().justify_between().gap_2().children(items)
    }
}

impl Render for TemplateGenerator {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.step {
            0 => self.step_one(cx),
            1 => self.step_two(window, cx),
            _ => self.step_three(cx),
        };
        let is_last = self.step == STEPS.len() - 1;
        div()
            .flex()
            .flex_col()
            .gap_4()
            .pr_1()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Steps"))
                    .child(
                        div()
                            .text_sm()
                            .text_color(color::muted_foreground())
                            .child(format!("Step {} of {}", self.step + 1, STEPS.len())),
                    ),
            )
            .child(self.stepper())
            .child(content)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("ai-back")
                            .variant(Variant::Secondary)
                            .disabled(self.step == 0)
                            .on_click(cx.listener(|this, _, _, cx| this.back(cx)))
                            .child("Back"),
                    )
                    .child(
                        Button::new("ai-next")
                            .disabled(self.next_disabled(cx))
                            .loading(self.pending)
                            .on_click(cx.listener(|this, _, window, cx| this.next(window, cx)))
                            .child(if is_last { "Create" } else { "Next" }),
                    ),
            )
    }
}
