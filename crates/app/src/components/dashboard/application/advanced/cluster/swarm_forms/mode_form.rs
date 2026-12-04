//! ≈ `swarm-forms/mode-form.tsx` (`modeSwarm`: `Replicated { Replicas }` ou `Global {}`).

use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Value, json};

use super::{actions, save};
use crate::components::dashboard::application::advanced::ServiceData;
use crate::components::dashboard::application::advanced::form::{self, FormSelect, FormSelectEvent, OnError, SelectOption};

pub struct ModeForm {
    service: Entity<ServiceData>,
    mode_type: Entity<FormSelect>,
    replicas: Entity<InputState>,
    pending: bool,
    _subscription: Subscription,
}

impl ModeForm {
    pub fn new(service: Entity<ServiceData>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mode_type = FormSelect::build(
            "Select mode type",
            vec![SelectOption::new("Replicated", "Replicated"), SelectOption::new("Global", "Global")],
            cx,
        );
        // `form.watch("type")`: mostrar/agochar Replicas.
        let subscription = cx.subscribe(&mode_type, |_, _, _: &FormSelectEvent, cx| cx.notify());
        let this = Self {
            service,
            mode_type,
            replicas: form::input_state("1", window, cx),
            pending: false,
            _subscription: subscription,
        };
        let current = this.service.read(cx).field("modeSwarm").cloned();
        if let Some(mode) = current {
            if let Some(replicated) = mode.get("Replicated") {
                this.mode_type.update(cx, |s, cx| s.set_value(Some("Replicated"), cx));
                form::set(&this.replicas, form::json_number_text(replicated.get("Replicas")), window, cx);
            } else if mode.get("Global").is_some() {
                this.mode_type.update(cx, |s, cx| s.set_value(Some("Global"), cx));
            }
        }
        this
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = match self.mode_type.read(cx).value() {
            // "If no type is selected, send null to clear the database"
            None => Value::Null,
            Some("Replicated") => {
                let text = form::value(&self.replicas, cx);
                let replicas = text.trim().parse::<f64>().ok().and_then(serde_json::Number::from_f64);
                match text.trim().parse::<i64>() {
                    Ok(n) => json!({ "Replicated": { "Replicas": n } }),
                    Err(_) => match replicas {
                        Some(n) => json!({ "Replicated": { "Replicas": n } }),
                        None => json!({ "Replicated": {} }),
                    },
                }
            }
            Some(_) => json!({ "Global": {} }),
        };
        self.pending = true;
        cx.notify();
        save(
            &self.service,
            "modeSwarm",
            value,
            ("Mode updated successfully", OnError::Toast("Error updating mode")),
            window,
            cx,
            |this, _| this.pending = false,
        );
    }
}

impl Render for ModeForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let replicated = self.mode_type.read(cx).value() == Some("Replicated");
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(form::item_described(
                "Mode Type",
                "Choose between replicated or global service mode",
                self.mode_type.clone(),
                None,
            ))
            .when(replicated, |el| {
                el.child(form::item_described(
                    "Replicas",
                    "Number of replicas to run",
                    form::input(&self.replicas),
                    None,
                ))
            })
            .child(actions(
                "Save Mode",
                self.pending,
                cx,
                |this: &mut Self, window, cx| {
                    this.mode_type.update(cx, |s, cx| s.set_value(None, cx));
                    form::set(&this.replicas, "", window, cx);
                },
                |this, window, cx| this.submit(window, cx),
            ))
    }
}
