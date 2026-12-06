//! ≈ `components/dashboard/settings/handle-ai.tsx`: diálogo "Add AI" / "Edit AI" (preset de
//! provedor, URL, API key, modelo con busca e `TestConnectionButton`).

use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use dokploy_api::routers::ai;
use dokploy_api::schema::ai::{AiCustomProvider, AiInput, Model};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use regex::Regex;

use crate::components::dashboard::application::form::{self as app_form, switch_card};
use crate::components::dashboard::settings::servers::ui;
use crate::components::dashboard::shared::{form, select_field};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::{Callback, api};

/// `AI_PROVIDERS`: os presets cando a organización non define provedores propios.
pub const AI_PROVIDERS: [(&str, &str); 11] = [
    ("OpenAI", "https://api.openai.com/v1"),
    ("Anthropic", "https://api.anthropic.com/v1"),
    ("Google Gemini", "https://generativelanguage.googleapis.com/v1beta"),
    ("Mistral", "https://api.mistral.ai/v1"),
    ("Cohere", "https://api.cohere.ai/v2"),
    ("Perplexity", "https://api.perplexity.ai"),
    ("DeepInfra", "https://api.deepinfra.com/v1/openai"),
    ("Ollama", "http://localhost:11434"),
    ("OpenRouter", "https://openrouter.ai/api/v1"),
    ("Z.AI", "https://api.z.ai/api/paas/v4"),
    ("MiniMax", "https://api.minimax.io/v1"),
];

/// `providerOptions`: os provedores propios se hai algún; se non, `AI_PROVIDERS`.
pub fn provider_options(custom: &[AiCustomProvider]) -> Vec<AiCustomProvider> {
    if custom.is_empty() {
        AI_PROVIDERS
            .iter()
            .map(|(name, api_url)| AiCustomProvider {
                name: (*name).into(),
                api_url: (*api_url).into(),
            })
            .collect()
    } else {
        custom.to_vec()
    }
}

/// Calquera Ollama no porto 11434 vai sen autenticación (localhost ou LAN);
/// Ollama Cloud (ollama.com no 443) pide API key.
pub fn is_local_ollama(api_url: &str) -> bool {
    api_url.contains(":11434")
}

/// `enabled` da query `ai.getModels`.
pub fn models_enabled(api_url: &str, api_key: &str) -> bool {
    !api_url.is_empty() && (is_local_ollama(api_url) || !api_key.is_empty())
}

/// `displayModels`: os modelos que conteñen a busca (sen maiúsculas); se o escollido
/// queda fóra do filtro pero existe, vai primeiro.
pub fn display_models(models: &[Model], value: &str, search: &str) -> Vec<String> {
    let search = search.to_lowercase();
    let filtered: Vec<String> = models
        .iter()
        .filter(|m| m.id.to_lowercase().contains(&search))
        .map(|m| m.id.clone())
        .collect();
    let selected_exists = models.iter().any(|m| m.id == value);
    if !value.is_empty() && !filtered.iter().any(|m| m == value) && selected_exists {
        std::iter::once(value.to_string()).chain(filtered).collect()
    } else {
        filtered
    }
}

/// `z.string().url()`: esquema, `//` e host sen espazos (o mesmo que `settings/git/dialog.rs`).
pub fn is_url(value: &str) -> bool {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[A-Za-z][A-Za-z0-9+.-]*://[^\s/?#]+\S*$").expect("regex"));
    RE.is_match(value)
}

/// `Schema` de zod: `name`, `apiUrl` e `model`.
pub fn validate(name: &str, api_url: &str, model: &str) -> HashMap<&'static str, &'static str> {
    let mut errors = HashMap::new();
    if name.is_empty() {
        errors.insert("name", "Name is required");
    }
    if !is_url(api_url) {
        errors.insert("apiUrl", "Please enter a valid URL");
    }
    if model.is_empty() {
        errors.insert("model", "Model is required");
    }
    errors
}

/// Abre o diálogo. `ai_id = None` engade unha configuración nova.
pub fn open(ai_id: Option<String>, on_saved: Callback, window: &mut Window, cx: &mut App) {
    let editing = ai_id.is_some();
    let view = cx.new(|cx| HandleAi::new(ai_id, on_saved, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(512.))
            .title(ui::dialog_header(
                if editing { "Edit AI" } else { "Add AI" },
                Some("Configure your AI provider settings"),
            ))
            .child(view.clone())
    });
}

pub struct HandleAi {
    ai_id: Option<String>,
    provider: Entity<select_field::State>,
    name: Entity<InputState>,
    api_url: Entity<InputState>,
    api_key: Entity<InputState>,
    model: Entity<InputState>,
    is_enabled: bool,
    /// `api.ai.getCustomProviders`
    custom_providers: Vec<AiCustomProvider>,
    /// `api.ai.getModels` (`None` coa query desactivada ou sen datos).
    models: Option<Vec<Model>>,
    models_error: Option<SharedString>,
    loading_models: bool,
    /// Descarta respostas de `getModels` vellas (a query cambia con cada tecla).
    models_generation: u64,
    picker_open: bool,
    picker_closed_at: Option<Instant>,
    model_search: Entity<InputState>,
    errors: HashMap<&'static str, &'static str>,
    pending: bool,
    testing: bool,
    on_saved: Callback,
    _subs: Vec<Subscription>,
}

impl HandleAi {
    fn new(ai_id: Option<String>, on_saved: Callback, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let options: Vec<(String, String)> =
            provider_options(&[]).into_iter().map(|p| (p.api_url, p.name)).collect();
        let provider = select_field::state("", options, window, cx);
        let name = app_form::input_state("My OpenAI Config", window, cx);
        let api_url = app_form::input_state("https://api.openai.com/v1", window, cx);
        let api_key = cx.new(|cx| InputState::new(window, cx).placeholder("sk-...").masked(true));
        let model = app_form::input_state("Enter model name (e.g. gpt-4o)", window, cx);
        let model_search = app_form::input_state("Search or type a custom model...", window, cx);

        let subs = vec![
            cx.subscribe_in(&provider, window, |this, _, event: &select_field::Event, window, cx| {
                let select_field::Event::Confirm(value) = event;
                let Some(value) = value.clone() else { return };
                if let Some(p) = provider_options(&this.custom_providers).into_iter().find(|p| p.api_url == value) {
                    app_form::set_input(&this.name, p.name, window, cx);
                    app_form::set_input(&this.api_url, p.api_url, window, cx);
                    app_form::set_input(&this.model, "", window, cx);
                    this.refresh_models(window, cx);
                }
            }),
            // "Reset model when user changes API URL / API Key"
            cx.subscribe_in(&api_url, window, Self::on_credentials_change),
            cx.subscribe_in(&api_key, window, Self::on_credentials_change),
            cx.subscribe(&model, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.subscribe(&model_search, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];

        let custom = api::call(cx, |c| async move { ai::get_custom_providers(&c).await });
        let one = ai_id.clone().map(|id| api::call(cx, move |c| async move { ai::one(&c, &id).await }));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(custom) = custom.await {
                this.update_in(cx, |this, window, cx| {
                    let options: Vec<(String, String)> =
                        provider_options(&custom).into_iter().map(|p| (p.api_url, p.name)).collect();
                    select_field::set_options(&this.provider, options, window, cx);
                    this.custom_providers = custom;
                    cx.notify();
                })
                .ok();
            }
            let Some(one) = one else { return };
            if let Ok(data) = one.await {
                this.update_in(cx, |this, window, cx| {
                    // `form.reset(...)`
                    let api_url = if data.api_url.is_empty() { "https://api.openai.com/v1".into() } else { data.api_url };
                    app_form::set_input(&this.name, data.name, window, cx);
                    app_form::set_input(&this.api_url, api_url, window, cx);
                    app_form::set_input(&this.api_key, data.api_key, window, cx);
                    app_form::set_input(&this.model, data.model, window, cx);
                    this.is_enabled = data.is_enabled;
                    this.refresh_models(window, cx);
                })
                .ok();
            }
        })
        .detach();

        window.defer(cx, {
            let name = name.clone();
            move |window, cx| name.update(cx, |s, cx| s.focus(window, cx))
        });

        Self {
            ai_id,
            provider,
            name,
            api_url,
            api_key,
            model,
            is_enabled: true,
            custom_providers: Vec::new(),
            models: None,
            models_error: None,
            loading_models: false,
            models_generation: 0,
            picker_open: false,
            picker_closed_at: None,
            model_search,
            errors: HashMap::new(),
            pending: false,
            testing: false,
            on_saved,
            _subs: subs,
        }
    }

    fn on_credentials_change(&mut self, _: &Entity<InputState>, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(event, InputEvent::Change) {
            return;
        }
        if !form::value(&self.model, cx).is_empty() {
            app_form::set_input(&self.model, "", window, cx);
        }
        self.refresh_models(window, cx);
    }

    /// Volve lanzar `ai.getModels` coa URL e a key actuais (con 300 ms de espera para non
    /// pedir a lista en cada tecla).
    fn refresh_models(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.models_generation += 1;
        let generation = self.models_generation;
        let api_url = form::value(&self.api_url, cx);
        let api_key = form::value(&self.api_key, cx);
        self.models = None;
        self.models_error = None;
        if !models_enabled(&api_url, &api_key) {
            self.set_loading_models(false, window, cx);
            cx.notify();
            return;
        }
        self.set_loading_models(true, window, cx);
        let ai_id = self.ai_id.clone();
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(300)).await;
            let current = this.read_with(cx, |this, _| this.models_generation == generation).unwrap_or(false);
            if !current {
                return;
            }
            let request = this
                .update(cx, |_, cx| {
                    api::call(cx, move |c| async move { ai::get_models(&c, &api_url, &api_key, ai_id.as_deref()).await })
                })
                .ok();
            let Some(request) = request else { return };
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                if this.models_generation != generation {
                    return;
                }
                match result {
                    Ok(models) => this.models = Some(models),
                    Err(err) => this.models_error = Some(ui::message(&err)),
                }
                this.set_loading_models(false, window, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn set_loading_models(&mut self, loading: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.loading_models = loading;
        let placeholder = if loading { "Loading models..." } else { "Enter model name (e.g. gpt-4o)" };
        self.model.update(cx, |s, cx| s.set_placeholder(placeholder, window, cx));
    }

    fn pick_model(&mut self, model: String, window: &mut Window, cx: &mut Context<Self>) {
        app_form::set_input(&self.model, model, window, cx);
        self.picker_open = false;
        app_form::set_input(&self.model_search, "", window, cx);
        cx.notify();
    }

    fn input(&self, cx: &App) -> AiInput {
        AiInput {
            name: form::value(&self.name, cx),
            api_url: form::value(&self.api_url, cx),
            api_key: form::value(&self.api_key, cx),
            model: form::value(&self.model, cx),
            is_enabled: self.is_enabled,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let input = self.input(cx);
        self.errors = validate(&input.name, &input.api_url, &input.model);
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }
        self.pending = true;
        let ai_id = self.ai_id.clone();
        let request = api::call(cx, move |c| async move {
            match ai_id {
                Some(id) => ai::update(&c, &id, &input).await,
                None => ai::create(&c, &input).await,
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("AI settings saved successfully", None, cx);
                        (this.on_saved)(window, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        sonner::error_with("Failed to save AI settings", Some(ui::message(&err)), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// `TestConnectionButton`
    fn test_connection(&mut self, cx: &mut Context<Self>) {
        if self.testing {
            return;
        }
        self.testing = true;
        let AiInput { api_url, api_key, model, .. } = self.input(cx);
        let ai_id = self.ai_id.clone();
        ui::fetch(
            cx,
            move |c| async move { ai::test_connection(&c, &api_url, &api_key, &model, ai_id.as_deref()).await },
            |this: &mut Self, r, cx| {
                this.testing = false;
                match r {
                    Ok(()) => {
                        sonner::success("Connection successful", None, cx);
                    }
                    Err(err) => {
                        sonner::error_with("Connection failed", Some(ui::message(&err)), cx);
                    }
                }
            },
        );
        cx.notify();
    }

    /// `Popover` + `Command` do campo "Model" cando hai lista de modelos.
    fn model_picker(&self, models: &[Model], cx: &mut Context<Self>) -> Div {
        let value = form::value(&self.model, cx);
        let search = form::value(&self.model_search, cx);
        let trigger = div()
            .id("ai-model-trigger")
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .h_10()
            .px_4()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::input())
            .bg(color::alpha(color::input(), if self.picker_open { 0.5 } else { 0.3 }))
            .hover(|s| s.bg(color::alpha(color::input(), 0.5)))
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .when(value.is_empty(), |el| el.text_color(color::muted_foreground()))
            .on_click(cx.listener(|this, _, window, cx| {
                let just_closed = this.picker_closed_at.is_some_and(|t| t.elapsed() < Duration::from_millis(200));
                this.picker_open = !this.picker_open && !just_closed;
                if this.picker_open {
                    this.model_search.update(cx, |s, cx| s.focus(window, cx));
                }
                cx.notify();
            }))
            .child(div().flex_1().min_w_0().truncate().child(if value.is_empty() {
                "Select a model".to_string()
            } else {
                value.clone()
            }))
            .child(icon(Lucide::ChevronDown).ml_2().flex_shrink_0().opacity(0.5));

        let menu = self.picker_open.then(|| {
            let shown = display_models(models, &value, &search);
            let body = if shown.is_empty() {
                // `CommandEmpty`
                if search.is_empty() {
                    div()
                        .py_6()
                        .text_center()
                        .text_sm()
                        .text_color(color::muted_foreground())
                        .child("No models found.")
                } else {
                    let custom = search.clone();
                    div().p_1().child(
                        div()
                            .id("ai-custom-model")
                            .w_full()
                            .px_2()
                            .py_1p5()
                            .rounded(radius::md())
                            .text_sm()
                            .cursor_pointer()
                            .hover(|s| s.bg(color::secondary()))
                            .on_click(cx.listener(move |this, _, window, cx| this.pick_model(custom.clone(), window, cx)))
                            .child(format!("Use custom model: \"{search}\"")),
                    )
                }
            } else {
                div().child(
                    div()
                        .id("ai-model-list")
                        .flex()
                        .flex_col()
                        .max_h(px(300.))
                        .overflow_y_scroll()
                        .p_1()
                        .children(shown.into_iter().enumerate().map(|(ix, id)| {
                            let selected = id == value;
                            let pick = id.clone();
                            div()
                                .id(("ai-model", ix))
                                .flex()
                                .items_center()
                                .px_2()
                                .py_1p5()
                                .rounded(radius::md())
                                .text_sm()
                                .cursor_pointer()
                                .hover(|s| s.bg(color::secondary()))
                                .on_click(cx.listener(move |this, _, window, cx| this.pick_model(pick.clone(), window, cx)))
                                .child(icon(Lucide::Check).mr_2().opacity(if selected { 1. } else { 0. }))
                                .child(id)
                        })),
                )
            };
            let content = div()
                .id("ai-model-content")
                .flex()
                .flex_col()
                .w(px(400.))
                .rounded(radius::lg())
                .bg(color::card())
                .text_color(color::foreground())
                .shadow_md()
                .border_1()
                .border_color(color::alpha(color::foreground(), 0.1))
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.picker_open = false;
                    this.picker_closed_at = Some(Instant::now());
                    cx.notify();
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .border_b_1()
                        .border_color(color::border())
                        .child(icon(Lucide::Search).text_color(color::muted_foreground()).opacity(0.5))
                        .child(Input::new(&self.model_search).appearance(false).h_9().text_sm()),
                )
                .child(body);
            div().absolute().top_full().left_0().size_0().child(
                deferred(
                    anchored()
                        .anchor(Anchor::TopLeft)
                        .snap_to_window_with_margin(px(8.))
                        .child(div().mt_1().child(content)),
                )
                .with_priority(gpui_kit::base::POPUP_PRIORITY),
            )
        });
        div().relative().w_full().child(trigger).children(menu)
    }
}

impl Render for HandleAi {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_custom = !self.custom_providers.is_empty();
        let api_url = form::value(&self.api_url, cx);
        let model = form::value(&self.model, cx);
        let local_ollama = is_local_ollama(&api_url);
        let has_models = !self.loading_models && self.models.as_ref().is_some_and(|m| !m.is_empty());
        let error = |key: &str| self.errors.get(key).copied();
        let field = |title: &'static str, control: AnyElement, desc: &'static str, err: Option<&'static str>| {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(form::label(title))
                .child(control)
                .child(form::description(desc))
                .when_some(err, |el, e| el.child(form::message(e)))
        };

        let model_control = if has_models {
            let models = self.models.clone().unwrap_or_default();
            self.model_picker(&models, cx).into_any_element()
        } else {
            form::input(&self.model).disabled(self.loading_models).into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .gap_2()
            .when_some(self.models_error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(form::label("Provider"))
                    .child(select_field::select(&self.provider, "Select a provider preset..."))
                    .child(div().text_xs().text_color(color::muted_foreground()).child(if has_custom {
                        "Select one of the providers defined by your organization"
                    } else {
                        "Quick-fill provider name and URL, or configure manually below"
                    })),
            )
            .child(field(
                "Name",
                form::input(&self.name).into_any_element(),
                "A name to identify this configuration",
                error("name"),
            ))
            .child(field(
                "API URL",
                form::input(&self.api_url).disabled(has_custom).into_any_element(),
                if has_custom {
                    "The API URL is defined by your organization's providers"
                } else {
                    "The base URL for your AI provider's API"
                },
                error("apiUrl"),
            ))
            .when(!local_ollama, |el| {
                el.child(field(
                    "API Key",
                    form::input(&self.api_key).into_any_element(),
                    "Your API key for authentication",
                    error("apiKey"),
                ))
            })
            .when(self.loading_models, |el| {
                el.child(div().text_sm().text_color(color::muted_foreground()).child("Loading models..."))
            })
            .child(field(
                "Model",
                model_control,
                "Select a model from the list or type a custom model name",
                error("model"),
            ))
            .child(switch_card(
                "ai-enabled",
                "Enable AI Features",
                "Turn on/off AI functionality",
                self.is_enabled,
                false,
                cx.listener(|this, _, _, cx| {
                    this.is_enabled = !this.is_enabled;
                    cx.notify();
                }),
            ))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .pt_4()
                    .child(
                        Button::new("ai-test-connection")
                            .variant(Variant::Outline)
                            .disabled(api_url.is_empty() || model.is_empty() || self.testing)
                            .on_click(cx.listener(|this, _, _, cx| this.test_connection(cx)))
                            .child(if self.testing {
                                ui::spinner("ai-testing").into_any_element()
                            } else {
                                icon(Lucide::Plug).into_any_element()
                            })
                            .child("Test Connection"),
                    )
                    .child(
                        Button::new("ai-submit")
                            .loading(self.pending)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .child(if self.ai_id.is_some() { "Update" } else { "Create" }),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use dokploy_api::schema::ai::{AiCustomProvider, Model};

    use super::{display_models, is_local_ollama, models_enabled, provider_options, validate};

    fn models(ids: &[&str]) -> Vec<Model> {
        ids.iter().map(|id| Model { id: (*id).into() }).collect()
    }

    #[test]
    fn ollama_and_models_query() {
        assert!(is_local_ollama("http://localhost:11434"));
        assert!(is_local_ollama("http://10.0.0.2:11434/api"));
        assert!(!is_local_ollama("https://ollama.com"));
        assert!(models_enabled("http://localhost:11434", ""));
        assert!(!models_enabled("https://api.openai.com/v1", ""));
        assert!(models_enabled("https://api.openai.com/v1", "sk"));
        assert!(!models_enabled("", "sk"));
    }

    #[test]
    fn display_models_like_dokploy() {
        let list = models(&["gpt-4o", "gpt-4o-mini", "o1"]);
        assert_eq!(display_models(&list, "", "MINI"), vec!["gpt-4o-mini"]);
        // O escollido vai primeiro aínda que o filtro o deixe fóra.
        assert_eq!(display_models(&list, "o1", "gpt-4o-"), vec!["o1", "gpt-4o-mini"]);
        // Un modelo propio que non está na lista non se engade.
        assert_eq!(display_models(&list, "custom", "zzz"), Vec::<String>::new());
    }

    #[test]
    fn presets_or_custom() {
        assert_eq!(provider_options(&[]).len(), 11);
        let custom = vec![AiCustomProvider {
            name: "Internal".into(),
            api_url: "https://llm.internal/v1".into(),
        }];
        assert_eq!(provider_options(&custom), custom);
    }

    #[test]
    fn schema_errors() {
        let errors = validate("", "nope", "");
        assert_eq!(errors.get("name"), Some(&"Name is required"));
        assert_eq!(errors.get("apiUrl"), Some(&"Please enter a valid URL"));
        assert_eq!(errors.get("model"), Some(&"Model is required"));
        assert!(validate("OpenAI", "https://api.openai.com/v1", "gpt-4o").is_empty());
    }
}
