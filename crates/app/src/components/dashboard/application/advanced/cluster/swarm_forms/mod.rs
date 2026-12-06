//! ≈ `advanced/cluster/swarm-forms`: un formulario por campo `*Swarm` do servizo.
//!
//! Os de campos simples (números e selects: restart policy, update/rollback config,
//! endpoint spec) compárten [`ScalarForm`]; o resto ten o seu propio ficheiro.

pub mod endpoint_spec_form;
pub mod health_check_form;
pub mod labels_form;
pub mod log_driver_form;
pub mod mode_form;
pub mod network_form;
pub mod placement_form;
pub mod restart_policy_form;
pub mod rollback_config_form;
pub mod stop_grace_period_form;
pub mod update_config_form;

use std::collections::HashMap;

use gpui_kit::component::input::InputState;
use gpui_kit::*;
use serde_json::{Map, Value};

use crate::components::dashboard::application::advanced::{ServiceData, json_number_text, parse_number, reload, update_service};
use crate::components::dashboard::shared::form_select::{FormSelect, SelectOption};
use crate::components::dashboard::shared::layout;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::form;
use crate::utils::api::OnError;
use crate::utils::api;

/// Gardar `{ <key>: value }` no servizo e recargalo (o `onSubmit` común dos formularios).
pub fn save<T: 'static>(
    service: &Entity<ServiceData>,
    key: &'static str,
    value: Value,
    (success, on_error): (&'static str, OnError),
    window: &mut Window,
    cx: &mut Context<T>,
    done: impl FnOnce(&mut T, &mut Context<T>) + 'static,
) {
    let mut fields = Map::new();
    fields.insert(key.into(), value);
    let request = update_service(service, fields, cx);
    let service = service.clone();
    api::mutate(request, success, on_error, window, cx, move |this, ok, _, cx| {
        if ok {
            reload(&service, cx);
        }
        done(this, cx);
    });
}

/// Botóns do pé: "Clear" (`variant="outline"`) e o de gardar.
pub fn actions<T: 'static>(
    save_label: &'static str,
    pending: bool,
    cx: &Context<T>,
    on_clear: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
    on_save: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Div {
    layout::footer()
        .child(
            Button::new("swarm-clear")
                .variant(Variant::Outline)
                .on_click(cx.listener(move |this, _, window, cx| {
                    on_clear(this, window, cx);
                    cx.notify();
                }))
                .child("Clear"),
        )
        .child(
            Button::new("swarm-save")
                .loading(pending)
                .on_click(cx.listener(move |this, _, window, cx| on_save(this, window, cx)))
                .child(save_label),
        )
}

/// Botón "Remove" (`variant="destructive" size="sm"`).
pub fn remove_button(id: impl Into<ElementId>) -> Button {
    Button::new(id).variant(Variant::Destructive).size(Size::Sm).child("Remove")
}

/// Botón "Add ..." (`variant="outline" size="sm"`).
pub fn add_button(id: impl Into<ElementId>, label: &'static str) -> Button {
    Button::new(id).variant(Variant::Outline).size(Size::Sm).child(label)
}

/// Lista de pares clave/valor (`labels`, `Options`, `DriverOptsEntries`).
pub struct KvRows {
    pub rows: Vec<(Entity<InputState>, Entity<InputState>)>,
    placeholders: (&'static str, &'static str),
}

impl KvRows {
    pub fn new(placeholders: (&'static str, &'static str)) -> Self {
        Self {
            rows: Vec::new(),
            placeholders,
        }
    }

    pub fn push(&mut self, key: &str, value: &str, window: &mut Window, cx: &mut App) {
        let k = form::input_state(self.placeholders.0, window, cx);
        let v = form::input_state(self.placeholders.1, window, cx);
        form::set_value(&k, key.to_string(), window, cx);
        form::set_value(&v, value.to_string(), window, cx);
        self.rows.push((k, v));
    }

    /// Enche dende un obxecto JSON (`Object.entries`).
    pub fn reset_from(&mut self, object: Option<&Value>, window: &mut Window, cx: &mut App) {
        self.rows.clear();
        if let Some(Value::Object(map)) = object {
            for (k, v) in map {
                let v = v.as_str().map(str::to_string).unwrap_or_else(|| json_number_text(Some(v)));
                self.push(k, &v, window, cx);
            }
        }
    }

    pub fn values(&self, cx: &App) -> Vec<(String, String)> {
        self.rows.iter().map(|(k, v)| (form::value(k, cx), form::value(v, cx))).collect()
    }

    /// `reduce((acc, {key, value}) => key && value ? acc[key] = value : acc, {})`
    pub fn to_object(&self, cx: &App) -> Map<String, Value> {
        self.values(cx)
            .into_iter()
            .filter(|(k, v)| !k.is_empty() && !v.is_empty())
            .map(|(k, v)| (k, Value::String(v)))
            .collect()
    }
}

/// Un campo dun [`ScalarForm`].
pub enum Field {
    /// `<Input type="number">`
    Number {
        key: &'static str,
        label: &'static str,
        desc: &'static str,
        placeholder: &'static str,
    },
    /// `<Select>` con `(valor, etiqueta)`.
    Select {
        key: &'static str,
        label: &'static str,
        desc: &'static str,
        placeholder: &'static str,
        options: &'static [(&'static str, &'static str)],
    },
}

impl Field {
    fn key(&self) -> &'static str {
        match self {
            Self::Number { key, .. } | Self::Select { key, .. } => key,
        }
    }
}

/// Definición dun formulario de campos simples.
pub struct ScalarSpec {
    /// Campo do servizo (`restartPolicySwarm`...).
    pub service_key: &'static str,
    pub fields: &'static [Field],
    pub success: &'static str,
    pub error: &'static str,
    pub save_label: &'static str,
}

enum Control {
    Number(Entity<InputState>),
    Select(Entity<FormSelect>),
}

/// Formulario de números e selects que garda un obxecto (`null` se todo está baleiro).
pub struct ScalarForm {
    service: Entity<ServiceData>,
    spec: &'static ScalarSpec,
    controls: Vec<Control>,
    errors: HashMap<&'static str, SharedString>,
    pending: bool,
}

impl ScalarForm {
    pub fn new(service: Entity<ServiceData>, spec: &'static ScalarSpec, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let controls = spec
            .fields
            .iter()
            .map(|f| match f {
                Field::Number { placeholder, .. } => Control::Number(form::input_state(*placeholder, window, cx)),
                Field::Select { placeholder, options, .. } => Control::Select(FormSelect::build(
                    placeholder,
                    options.iter().map(|(v, l)| SelectOption::new(*v, *l)).collect(),
                    cx,
                )),
            })
            .collect();
        let mut this = Self {
            service,
            spec,
            controls,
            errors: HashMap::new(),
            pending: false,
        };
        this.reset(window, cx);
        this
    }

    /// `form.reset(data.<key>)`
    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.service.read(cx).field(self.spec.service_key).cloned();
        let Some(current) = current else { return };
        self.fill(Some(&current), window, cx);
    }

    fn fill(&mut self, object: Option<&Value>, window: &mut Window, cx: &mut Context<Self>) {
        for (field, control) in self.spec.fields.iter().zip(&self.controls) {
            let value = object.and_then(|o| o.get(field.key()));
            match control {
                Control::Number(state) => form::set_value(state, json_number_text(value), window, cx),
                Control::Select(select) => {
                    let v = value.and_then(Value::as_str).map(str::to_string);
                    select.update(cx, |s, cx| s.set_value(v.clone().unwrap_or_default(), cx));
                }
            }
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.errors.clear();
        let mut object = Map::new();
        for (field, control) in self.spec.fields.iter().zip(&self.controls) {
            match control {
                Control::Number(state) => match parse_number(&form::value(state, cx)) {
                    Ok(Some(n)) => {
                        object.insert(field.key().into(), n);
                    }
                    Ok(None) => {}
                    Err(e) => {
                        self.errors.insert(field.key(), e);
                    }
                },
                Control::Select(select) => {
                    if let Some(v) = select.read(cx).selected() {
                        object.insert(field.key().into(), v.into());
                    }
                }
            }
        }
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }
        // "Check if all values are empty, if so, send null to clear the database"
        let value = if object.is_empty() { Value::Null } else { Value::Object(object) };
        self.pending = true;
        cx.notify();
        save(
            &self.service,
            self.spec.service_key,
            value,
            (self.spec.success, OnError::Toast(self.spec.error)),
            window,
            cx,
            |this, _| this.pending = false,
        );
    }
}

impl Render for ScalarForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fields = self.spec.fields.iter().zip(&self.controls).map(|(field, control)| {
            let (label, desc) = match field {
                Field::Number { label, desc, .. } | Field::Select { label, desc, .. } => (*label, *desc),
            };
            let control = match control {
                Control::Number(state) => form::input(state).into_any_element(),
                Control::Select(select) => select.clone().into_any_element(),
            };
            form::field_described(label, desc, control, self.errors.get(field.key()).cloned())
        });
        div()
            .flex()
            .flex_col()
            .gap_4()
            .children(fields)
            .child(actions(
                self.spec.save_label,
                self.pending,
                cx,
                |this: &mut Self, window, cx| {
                    this.errors.clear();
                    this.fill(None, window, cx);
                },
                |this, window, cx| this.submit(window, cx),
            ))
    }
}
