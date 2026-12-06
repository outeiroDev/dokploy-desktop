//! ≈ `components/dashboard/settings/logs-and-metrics/handle-telemetry-provider.tsx`: diálogo
//! "Add a provider" / "Edit provider" (tipo, sinais, credenciais do adaptador e "Test connection").
//!
//! Os campos de credenciais saen de `telemetryProvider.availableTypes` (`credentialFields`),
//! coma en Dokploy. As iconas dos `SelectItem` de provedor non se pintan (o `Select` de
//! gpui-kit só leva texto); a icona sae nas filas da lista.

use std::collections::{HashMap, HashSet};

use dokploy_api::routers::telemetry_provider;
use dokploy_api::schema::telemetry_provider::{
    AvailableType, CredentialField, TelemetryProvider, TelemetryProviderInput, VectorAgentTarget,
};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use futures::FutureExt as _;
use gpui_kit::*;
use serde_json::{Map, Value};

use crate::components::dashboard::settings::servers::ui;
use crate::components::dashboard::shared::{form, select_field};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::{sonner, switch};
use crate::globals::color;
use crate::utils::{Callback, api};

/// `TOP_LEVEL_KEYS`: van como columnas cifradas; o resto vai en `extraConfig`.
pub const TOP_LEVEL_KEYS: [&str; 3] = ["endpoint", "apiKey", "apiSecret"];

fn is_top_level(key: &str) -> bool {
    TOP_LEVEL_KEYS.contains(&key)
}

/// `SIGNAL_OPTIONS`: (valor, etiqueta, sinais).
pub const SIGNAL_OPTIONS: [(&str, &str, &[&str]); 3] = [
    ("logs", "Logs", &["logs"]),
    ("metrics", "Metrics", &["metrics"]),
    ("logs,metrics", "Logs & Metrics", &["logs", "metrics"]),
];

/// `toSignals`
pub fn to_signals(value: &str) -> Vec<String> {
    SIGNAL_OPTIONS
        .iter()
        .find(|(v, _, _)| *v == value)
        .map(|(_, _, s)| s.iter().map(|s| (*s).to_string()).collect())
        .unwrap_or_default()
}

/// `signalOptions`: as opcións que admite o tipo escollido.
pub fn signal_options(selected: Option<&AvailableType>) -> Vec<(&'static str, &'static str)> {
    SIGNAL_OPTIONS
        .iter()
        .filter(|(_, _, signals)| signals.iter().all(|s| selected.is_some_and(|t| t.signals.iter().any(|x| x == s))))
        .map(|(v, l, _)| (*v, *l))
        .collect()
}

/// `visibleFields`: os campos sen `signal` ou cun sinal escollido.
pub fn visible_fields<'a>(selected: Option<&'a AvailableType>, signals: &[String]) -> Vec<&'a CredentialField> {
    selected
        .map(|t| {
            t.credential_fields
                .iter()
                .filter(|f| f.signal.as_ref().is_none_or(|s| signals.contains(s)))
                .collect()
        })
        .unwrap_or_default()
}

/// O estado de `fields` e `clearedKeys` que miran `buildPayload` e as validacións.
#[derive(Debug, Default, Clone)]
pub struct Credentials {
    pub values: HashMap<String, String>,
    pub cleared: HashSet<String>,
    pub initial: HashMap<String, String>,
    pub editing: bool,
}

impl Credentials {
    fn value(&self, key: &str) -> &str {
        self.values.get(key).map(String::as_str).unwrap_or_default()
    }

    fn is_cleared(&self, key: &str) -> bool {
        self.cleared.contains(key)
    }

    /// `buildPayload` (sen `name`, `providerType`, `signals` e `enabled`).
    pub fn apply(&self, fields: &[&CredentialField], payload: &mut TelemetryProviderInput) {
        let mut extra = Map::new();
        let mut has_extra = false;
        for field in fields {
            let value = self.value(&field.key);
            if is_top_level(&field.key) {
                let slot = match field.key.as_str() {
                    "endpoint" => &mut payload.endpoint,
                    "apiKey" => &mut payload.api_key,
                    _ => &mut payload.api_secret,
                };
                if !value.is_empty() {
                    *slot = Some(Some(value.to_string()));
                } else if self.is_cleared(&field.key) {
                    *slot = Some(None);
                }
            } else {
                has_extra = true;
                extra.insert(field.key.clone(), Value::String(value.to_string()));
            }
        }
        if has_extra {
            payload.extra_config = Some(extra);
        }
    }

    /// `validateRequiredFields`: (clave, mensaxe) dos obrigatorios baleiros.
    pub fn required_errors(&self, fields: &[&CredentialField]) -> Vec<(String, String)> {
        fields
            .iter()
            .filter(|f| {
                let keeps_stored = self.editing && is_top_level(&f.key) && !self.is_cleared(&f.key);
                f.required && self.value(&f.key).is_empty() && !keeps_stored
            })
            .map(|f| (f.key.clone(), format!("{} is required", f.label)))
            .collect()
    }

    /// `touchedAnyCredentialField`
    pub fn touched_any(&self, fields: &[&CredentialField]) -> bool {
        self.touched_top_level(fields) > 0 || self.touched_extra(fields)
    }

    fn touched_top_level(&self, fields: &[&CredentialField]) -> usize {
        fields
            .iter()
            .filter(|f| is_top_level(&f.key) && (!self.value(&f.key).is_empty() || self.is_cleared(&f.key)))
            .count()
    }

    fn touched_extra(&self, fields: &[&CredentialField]) -> bool {
        fields.iter().any(|f| {
            !is_top_level(&f.key)
                && self.value(&f.key) != self.initial.get(&f.key).map(String::as_str).unwrap_or_default()
        })
    }

    /// `isPartiallyTouched`: ao editar, cambiouse algo pero non todas as credenciais.
    pub fn partially_touched(&self, fields: &[&CredentialField]) -> bool {
        let top_level = fields.iter().filter(|f| is_top_level(&f.key)).count();
        self.editing && self.touched_any(fields) && self.touched_top_level(fields) < top_level
    }
}

/// Placeholder dun campo de credenciais.
pub fn placeholder_for(field: &CredentialField, editing: bool, cleared: bool) -> String {
    if cleared {
        "Will be cleared on update".into()
    } else if editing && is_top_level(&field.key) {
        "Leave blank to keep existing".into()
    } else {
        field.placeholder.clone().unwrap_or_default()
    }
}

/// `agentsUsingProvider`: nomes dos servidores que envían a este provedor.
pub fn agents_using_provider(targets: &[VectorAgentTarget], telemetry_provider_id: &str) -> String {
    targets
        .iter()
        .filter(|t| t.telemetry_provider_ids.iter().any(|id| id == telemetry_provider_id))
        .map(|t| t.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// `extraConfig` como `Record<string, string>`.
fn extra_config_strings(provider: &TelemetryProvider) -> HashMap<String, String> {
    provider
        .extra_config
        .clone()
        .unwrap_or_default()
        .into_iter()
        .map(|(k, v)| {
            let v = match v {
                Value::String(s) => s,
                Value::Null => String::new(),
                other => other.to_string(),
            };
            (k, v)
        })
        .collect()
}

/// Abre o diálogo. `targets` é o `serverStatus` que hai en caché (para o aviso de re-apply).
pub fn open(
    telemetry_provider_id: Option<String>,
    targets: Vec<VectorAgentTarget>,
    on_saved: Callback,
    window: &mut Window,
    cx: &mut App,
) {
    let editing = telemetry_provider_id.is_some();
    let view = cx.new(|cx| HandleTelemetryProvider::new(telemetry_provider_id, targets, on_saved, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(512.))
            .title(ui::dialog_header(
                if editing { "Edit provider" } else { "Add a provider" },
                Some(
                    "Vector ships container logs and host/container metrics from every server you deploy it on to this provider.",
                ),
            ))
            .child(view.clone())
    });
}

pub struct HandleTelemetryProvider {
    telemetry_provider_id: Option<String>,
    targets: Vec<VectorAgentTarget>,
    /// `api.telemetryProvider.availableTypes`
    available_types: Vec<AvailableType>,
    /// `api.telemetryProvider.one`
    provider: Option<TelemetryProvider>,
    name: Entity<InputState>,
    provider_type: Entity<select_field::State>,
    signals: Entity<select_field::State>,
    /// Un campo por `"<tipo>/<clave>"`.
    inputs: HashMap<String, Entity<InputState>>,
    cleared: HashSet<String>,
    initial: HashMap<String, String>,
    enabled: bool,
    errors: HashMap<String, SharedString>,
    /// O `error.message` da última mutation (gardar ou probar) que fallou.
    alert: Option<SharedString>,
    saving: bool,
    testing: bool,
    on_saved: Callback,
    _subs: Vec<Subscription>,
}

impl HandleTelemetryProvider {
    fn new(
        telemetry_provider_id: Option<String>,
        targets: Vec<VectorAgentTarget>,
        on_saved: Callback,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. Production Loki"));
        let provider_type = select_field::state("", Vec::<(String, String)>::new(), window, cx);
        let signals = select_field::state("", Vec::<(String, String)>::new(), window, cx);
        let subs = vec![
            cx.subscribe_in(&provider_type, window, |this, _, _: &select_field::Event, window, cx| {
                // `form.setValue("signals", ""); form.setValue("fields", {}); form.clearErrors()`
                this.on_type_change(window, cx);
                for state in this.inputs.values() {
                    state.update(cx, |s, cx| s.set_value("", window, cx));
                }
                this.errors.clear();
                cx.notify();
            }),
            cx.subscribe(&signals, |_, _, _: &select_field::Event, cx| cx.notify()),
        ];

        let types = api::call(cx, |c| async move { telemetry_provider::available_types(&c).await });
        let one = telemetry_provider_id
            .clone()
            .map(|id| api::call(cx, move |c| async move { telemetry_provider::one(&c, &id).await }));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(types) = types.await {
                this.update_in(cx, |this, window, cx| {
                    let options: Vec<(String, String)> =
                        types.iter().map(|t| (t.provider_type.clone(), t.label.clone())).collect();
                    select_field::set_options(&this.provider_type, options, window, cx);
                    this.available_types = types;
                    cx.notify();
                })
                .ok();
            }
            let Some(one) = one else { return };
            if let Ok(provider) = one.await {
                this.update_in(cx, |this, window, cx| this.fill(provider, window, cx)).ok();
            }
        })
        .detach();

        window.defer(cx, {
            let name = name.clone();
            move |window, cx| name.update(cx, |s, cx| s.focus(window, cx))
        });

        Self {
            telemetry_provider_id,
            targets,
            available_types: Vec::new(),
            provider: None,
            name,
            provider_type,
            signals,
            inputs: HashMap::new(),
            cleared: HashSet::new(),
            initial: HashMap::new(),
            enabled: true,
            errors: HashMap::new(),
            alert: None,
            saving: false,
            testing: false,
            on_saved,
            _subs: subs,
        }
    }

    fn type_value(&self, cx: &App) -> String {
        select_field::value(&self.provider_type, cx)
    }

    fn selected_type(&self, cx: &App) -> Option<&AvailableType> {
        let value = self.type_value(cx);
        self.available_types.iter().find(|t| t.provider_type == value)
    }

    /// Opcións de "Sends" e campos do tipo escollido (o valor de "Sends" queda baleiro).
    fn on_type_change(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selected = self.selected_type(cx).cloned();
        select_field::set_options(&self.signals, signal_options(selected.as_ref()), window, cx);
        select_field::set_value(&self.signals, "", window, cx);
        let Some(selected) = selected else { return };
        for field in &selected.credential_fields {
            let key = format!("{}/{}", selected.provider_type, field.key);
            if self.inputs.contains_key(&key) {
                continue;
            }
            let masked = field.field_type == "password";
            let placeholder = SharedString::from(placeholder_for(field, self.telemetry_provider_id.is_some(), false));
            let state = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).masked(masked));
            // `form.watch("fields")`
            self._subs.push(cx.subscribe(&state, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }));
            self.inputs.insert(key, state);
        }
    }

    /// `form.reset(...)` co que devolve `telemetryProvider.one`.
    fn fill(&mut self, provider: TelemetryProvider, window: &mut Window, cx: &mut Context<Self>) {
        let extra = extra_config_strings(&provider);
        self.name.update(cx, |s, cx| s.set_value(provider.name.clone(), window, cx));
        select_field::set_value(&self.provider_type, &provider.provider_type, window, cx);
        self.on_type_change(window, cx);
        select_field::set_value(&self.signals, &provider.signals.join(","), window, cx);
        self.enabled = provider.enabled;
        for (key, value) in &extra {
            if let Some(state) = self.inputs.get(&format!("{}/{key}", provider.provider_type)) {
                state.update(cx, |s, cx| s.set_value(value.clone(), window, cx));
            }
        }
        self.initial = extra;
        self.cleared.clear();
        self.provider = Some(provider);
        cx.notify();
    }

    fn input_for(&self, key: &str, cx: &App) -> Option<&Entity<InputState>> {
        self.inputs.get(&format!("{}/{key}", self.type_value(cx)))
    }

    fn credentials(&self, cx: &App) -> Credentials {
        let ty = self.type_value(cx);
        let prefix = format!("{ty}/");
        Credentials {
            values: self
                .inputs
                .iter()
                .filter_map(|(k, s)| k.strip_prefix(&prefix).map(|k| (k.to_string(), form::value(s, cx))))
                .collect(),
            cleared: self.cleared.clone(),
            initial: self.initial.clone(),
            editing: self.telemetry_provider_id.is_some(),
        }
    }

    fn signals_value(&self, cx: &App) -> String {
        select_field::value(&self.signals, cx)
    }

    fn visible(&self, cx: &App) -> Vec<CredentialField> {
        let signals = to_signals(&self.signals_value(cx));
        visible_fields(self.selected_type(cx), &signals).into_iter().cloned().collect()
    }

    fn payload(&self, cx: &App) -> TelemetryProviderInput {
        let mut payload = TelemetryProviderInput {
            name: form::value(&self.name, cx),
            provider_type: self.type_value(cx),
            signals: to_signals(&self.signals_value(cx)),
            enabled: self.enabled,
            ..Default::default()
        };
        let fields = self.visible(cx);
        self.credentials(cx).apply(&fields.iter().collect::<Vec<_>>(), &mut payload);
        payload
    }

    /// `form.trigger(["providerType", "signals"])`
    fn validate_type_and_signals(&mut self, cx: &App) -> bool {
        let mut valid = true;
        if self.type_value(cx).is_empty() {
            self.errors.insert("providerType".into(), "Provider is required".into());
            valid = false;
        }
        if self.signals_value(cx).is_empty() {
            self.errors.insert("signals".into(), "Select what this provider sends".into());
            valid = false;
        }
        valid
    }

    fn validate_required_fields(&mut self, cx: &App) -> bool {
        let fields = self.visible(cx);
        let errors = self.credentials(cx).required_errors(&fields.iter().collect::<Vec<_>>());
        let valid = errors.is_empty();
        for (key, message) in errors {
            self.errors.insert(format!("fields.{key}"), message.into());
        }
        valid
    }

    fn on_test(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.testing {
            return;
        }
        self.errors.clear();
        if !self.validate_type_and_signals(cx) {
            cx.notify();
            return;
        }
        let fields = self.visible(cx);
        let touched = self.credentials(cx).touched_any(&fields.iter().collect::<Vec<_>>());
        let request = match self.telemetry_provider_id.clone() {
            Some(id) if !touched => {
                let signals = to_signals(&self.signals_value(cx));
                let changed = self.provider.as_ref().is_some_and(|p| p.signals.join(",") != self.signals_value(cx));
                api::call(cx, move |c| async move {
                    telemetry_provider::test_connection_by_id(&c, &id, changed.then_some(signals.as_slice())).await
                })
                .boxed_local()
            }
            _ => {
                if !self.validate_required_fields(cx) {
                    cx.notify();
                    return;
                }
                let payload = self.payload(cx);
                api::call(cx, move |c| async move { telemetry_provider::test_connection(&c, &payload).await })
                    .boxed_local()
            }
        };
        self.testing = true;
        self.alert = None;
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.testing = false;
                match result {
                    // `showTestResult`
                    Ok(r) => match r.warning {
                        Some(warning) => {
                            sonner::message(warning, cx);
                        }
                        None => {
                            sonner::success("Connection tested successfully", None, cx);
                        }
                    },
                    Err(err) => {
                        let message = ui::message(&err);
                        this.alert = Some(message.clone());
                        sonner::error(message, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn on_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        // `form.handleSubmit`: primeiro o esquema de zod, despois `validateRequiredFields`.
        self.errors.clear();
        let mut valid = self.validate_type_and_signals(cx);
        if form::value(&self.name, cx).is_empty() {
            self.errors.insert("name".into(), "Name is required".into());
            valid = false;
        }
        if !valid || !self.validate_required_fields(cx) {
            cx.notify();
            return;
        }
        let payload = self.payload(cx);
        let id = self.telemetry_provider_id.clone();
        self.saving = true;
        self.alert = None;
        let request = api::call(cx, move |c| async move {
            match id {
                Some(id) => telemetry_provider::update(&c, &id, &payload).await,
                None => telemetry_provider::create(&c, &payload).await.map(|()| Default::default()),
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.saving = false;
                let editing = this.telemetry_provider_id.is_some();
                match result {
                    Err(err) => {
                        this.alert = Some(ui::message(&err));
                        sonner::error(if editing { "Error updating provider" } else { "Error adding provider" }, cx);
                    }
                    Ok(result) => {
                        (this.on_saved)(window, cx);
                        let agents = this
                            .telemetry_provider_id
                            .as_deref()
                            .map(|id| agents_using_provider(&this.targets, id))
                            .unwrap_or_default();
                        if let Some(warning) = result.warning {
                            sonner::warning("Provider updated", Some(warning.into()), cx);
                        } else {
                            let description = (result.reapplied && !agents.is_empty())
                                .then(|| format!("The Vector agent on {agents} was re-applied.").into());
                            sonner::success(
                                if editing { "Provider updated" } else { "Provider added" },
                                description,
                                cx,
                            );
                        }
                        window.close_dialog(cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
}

impl Render for HandleTelemetryProvider {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editing = self.telemetry_provider_id.is_some();
        let type_value = self.type_value(cx);
        let has_type = self.selected_type(cx).is_some();
        let fields = self.visible(cx);
        let field_refs: Vec<&CredentialField> = fields.iter().collect();
        let partially_touched = self.credentials(cx).partially_touched(&field_refs);
        let error = |key: &str| self.errors.get(key).cloned();

        let rows: Vec<Div> = fields
            .iter()
            .map(|f| {
                let cleared = self.cleared.contains(&f.key);
                let control = self.input_for(&f.key, cx).cloned().map(|state| {
                    let key = f.key.clone();
                    let field = f.clone();
                    div()
                        .flex()
                        .gap_2()
                        .child(div().flex_1().min_w_0().child(form::input(&state).disabled(cleared)))
                        .when(editing && is_top_level(&f.key) && !f.required, |el| {
                            el.child(
                                Button::new(SharedString::from(format!("clear-{key}")))
                                    .variant(Variant::Outline)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        if !this.cleared.remove(&key) {
                                            this.cleared.insert(key.clone());
                                        }
                                        let placeholder = placeholder_for(&field, true, this.cleared.contains(&key));
                                        state.update(cx, |s, cx| {
                                            s.set_value("", window, cx);
                                            s.set_placeholder(placeholder, window, cx);
                                        });
                                        cx.notify();
                                    }))
                                    .child(if cleared { "Keep" } else { "Clear" }),
                            )
                        })
                });
                let label = format!("{}{}", f.label, if f.required { "" } else { " (Optional)" });
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(form::label(label))
                    .when_some(f.help_text.clone(), |el, h| el.child(form::description(h)))
                    .children(control)
                    .when_some(error(&format!("fields.{}", f.key)), |el, e| el.child(form::message(e)))
            })
            .collect();

        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.alert.clone(), |el, a| el.child(alert_block(AlertType::Error, a)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(form::label("Name"))
                    .child(form::input(&self.name))
                    .when_some(error("name"), |el, e| el.child(form::message(e))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(form::label("Provider"))
                    .child(select_field::select(&self.provider_type, "Select a provider").disabled(editing))
                    .when_some(error("providerType"), |el, e| el.child(form::message(e))),
            )
            .when(has_type, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(form::label("Sends"))
                        .child(select_field::select(&self.signals, "Select what this provider sends"))
                        .when_some(error("signals"), |el, e| el.child(form::message(e))),
                )
            })
            .children(rows)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(switch::switch("telemetry-enabled", self.enabled, false, cx.listener(|this, _, _, cx| {
                        this.enabled = !this.enabled;
                        cx.notify();
                    })))
                    .child(form::label("Enabled")),
            )
            // `DialogFooter`
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .when(partially_touched, |el| {
                        el.child(div().text_xs().text_color(color::muted_foreground()).child(
                            "You changed something that needs a fresh credential to test — fill in every credential field to test with the new values, or revert it to test with what's already saved.",
                        ))
                    })
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .gap_2()
                            .child(
                                Button::new("telemetry-test")
                                    .variant(Variant::Secondary)
                                    .loading(self.testing)
                                    .disabled(type_value.is_empty() || partially_touched)
                                    .on_click(cx.listener(|this, _, window, cx| this.on_test(window, cx)))
                                    .child("Test connection"),
                            )
                            .child(
                                Button::new("telemetry-submit")
                                    .loading(self.saving)
                                    .disabled(self.saving)
                                    .on_click(cx.listener(|this, _, window, cx| this.on_submit(window, cx)))
                                    .child(if editing { "Update" } else { "Create" }),
                            ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use dokploy_api::schema::telemetry_provider::{
        AvailableType, CredentialField, TelemetryProviderInput, VectorAgentTarget,
    };

    use super::{Credentials, agents_using_provider, signal_options, to_signals, visible_fields};

    fn field(key: &str, required: bool, signal: Option<&str>) -> CredentialField {
        CredentialField {
            key: key.into(),
            label: key.to_uppercase(),
            required,
            signal: signal.map(Into::into),
            ..Default::default()
        }
    }

    fn creds(values: &[(&str, &str)], editing: bool) -> Credentials {
        Credentials {
            values: values.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect(),
            editing,
            ..Default::default()
        }
    }

    #[test]
    fn signals_and_fields() {
        assert_eq!(to_signals("logs,metrics"), vec!["logs", "metrics"]);
        assert!(to_signals("").is_empty());
        let ty = AvailableType {
            provider_type: "loki".into(),
            signals: vec!["logs".into()],
            credential_fields: vec![field("endpoint", true, None), field("tenant", false, Some("metrics"))],
            ..Default::default()
        };
        assert_eq!(signal_options(Some(&ty)), vec![("logs", "Logs")]);
        assert!(signal_options(None).is_empty());
        assert_eq!(visible_fields(Some(&ty), &["logs".into()]).len(), 1);
        assert_eq!(visible_fields(Some(&ty), &["logs".into(), "metrics".into()]).len(), 2);
    }

    #[test]
    fn payload_like_build_payload() {
        let (endpoint, key, region) = (field("endpoint", true, None), field("apiKey", false, None), field("region", false, None));
        let fields = [&endpoint, &key, &region];
        let mut c = creds(&[("endpoint", "https://loki"), ("region", "eu")], true);
        c.cleared.insert("apiKey".into());
        let mut payload = TelemetryProviderInput::default();
        c.apply(&fields, &mut payload);
        assert_eq!(payload.endpoint, Some(Some("https://loki".into())));
        assert_eq!(payload.api_key, Some(None));
        assert_eq!(payload.api_secret, None);
        assert_eq!(payload.extra_config.unwrap().get("region").unwrap(), "eu");
        let json = serde_json::to_value(TelemetryProviderInput { api_key: Some(None), ..Default::default() }).unwrap();
        assert!(json.get("apiKey").unwrap().is_null());
        assert!(json.get("endpoint").is_none());
    }

    #[test]
    fn required_and_touched() {
        let (endpoint, key, region) = (field("endpoint", true, None), field("apiKey", true, None), field("region", true, None));
        let fields = [&endpoint, &key, &region];
        // Ao crear, todo obrigatorio.
        assert_eq!(creds(&[], false).required_errors(&fields).len(), 3);
        // Ao editar, as credenciais gardadas valen; `region` non.
        let editing = creds(&[], true);
        assert_eq!(editing.required_errors(&fields), vec![("region".into(), "REGION is required".into())]);
        assert!(!editing.partially_touched(&fields));
        let one = creds(&[("endpoint", "x")], true);
        assert!(one.touched_any(&fields));
        assert!(one.partially_touched(&fields));
        assert!(!creds(&[("endpoint", "x"), ("apiKey", "y")], true).partially_touched(&fields));
        let mut extra = creds(&[("region", "us")], true);
        extra.initial.insert("region".into(), "us".into());
        assert!(!extra.touched_any(&fields));
    }

    #[test]
    fn agents() {
        let targets = [
            VectorAgentTarget {
                name: "Dokploy".into(),
                telemetry_provider_ids: vec!["a".into()],
                ..Default::default()
            },
            VectorAgentTarget {
                name: "vps".into(),
                telemetry_provider_ids: vec!["a".into(), "b".into()],
                ..Default::default()
            },
        ];
        assert_eq!(agents_using_provider(&targets, "a"), "Dokploy, vps");
        assert_eq!(agents_using_provider(&targets, "b"), "vps");
        assert_eq!(agents_using_provider(&targets, "c"), "");
    }
}
