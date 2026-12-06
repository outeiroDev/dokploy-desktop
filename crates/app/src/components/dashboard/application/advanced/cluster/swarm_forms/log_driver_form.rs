//! ≈ `swarm-forms/log-driver-form.tsx` (`logDriverSwarm`: `{ Name, Options }`).

use gpui_kit::*;
use serde_json::{Map, Value};

use super::labels_form::kv_rows;
use super::{KvRows, actions, add_button, save};
use crate::components::dashboard::application::advanced::ServiceData;
use crate::components::dashboard::shared::form_select::{FormSelect, SelectOption};
use crate::components::ui::form;
use crate::utils::api::OnError;

const LOG_DRIVERS: &[&str] = &[
    "json-file", "local", "none", "syslog", "journald", "gelf", "fluentd", "awslogs", "splunk",
];

pub struct LogDriverForm {
    service: Entity<ServiceData>,
    name: Entity<FormSelect>,
    options: KvRows,
    pending: bool,
}

impl LogDriverForm {
    pub fn new(service: Entity<ServiceData>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = FormSelect::build(
            "Docker daemon default",
            LOG_DRIVERS.iter().map(|d| SelectOption::new(*d, *d)).collect(),
            cx,
        );
        let mut options = KvRows::new(("max-size", "10m"));
        let current = service.read(cx).field("logDriverSwarm").cloned();
        if let Some(ld) = current {
            let driver = ld.get("Name").and_then(Value::as_str).map(str::to_string);
            name.update(cx, |s, cx| s.set_value(driver.clone().unwrap_or_default(), cx));
            options.reset_from(ld.get("Options"), window, cx);
        }
        Self {
            service,
            name,
            options,
            pending: false,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let options = self.options.to_object(cx);
        let value = match self.name.read(cx).selected() {
            Some(name) if !name.is_empty() => {
                let mut object = Map::new();
                object.insert("Name".into(), name.into());
                if !options.is_empty() {
                    object.insert("Options".into(), Value::Object(options));
                }
                Value::Object(object)
            }
            _ => Value::Null,
        };
        self.pending = true;
        cx.notify();
        save(
            &self.service,
            "logDriverSwarm",
            value,
            ("Log driver updated successfully", OnError::Toast("Error updating log driver")),
            window,
            cx,
            |this, _| this.pending = false,
        );
    }
}

impl Render for LogDriverForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = kv_rows(&self.options, "log-option-remove", cx, |this: &mut Self, ix| {
            if ix < this.options.rows.len() {
                this.options.rows.remove(ix);
            }
        });
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(form::field_described(
                "Driver",
                "Log driver for the service containers. Leave empty to use the Docker daemon default.",
                self.name.clone(),
                None,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(form::label("Options"))
                    .child(form::description(
                        "Driver options, e.g. max-size=10m and max-file=3 to rotate json-file logs",
                    ))
                    .child(
                        div().flex().flex_col().gap_2().mt_2().children(rows).child(div().child(
                            add_button("log-option-add", "Add Option").on_click(cx.listener(|this, _, window, cx| {
                                this.options.push("", "", window, cx);
                                cx.notify();
                            })),
                        )),
                    ),
            )
            .child(actions(
                "Save Log Driver",
                self.pending,
                cx,
                |this: &mut Self, _, cx| {
                    this.name.update(cx, |s, cx| s.set_value("", cx));
                    this.options.rows.clear();
                },
                |this, window, cx| this.submit(window, cx),
            ))
    }
}
