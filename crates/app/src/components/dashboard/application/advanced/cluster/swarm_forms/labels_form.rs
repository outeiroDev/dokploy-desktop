//! ≈ `swarm-forms/labels-form.tsx` (`labelsSwarm`: obxecto clave → valor).

use gpui_kit::*;
use serde_json::Value;

use super::{KvRows, actions, add_button, remove_button, save};
use crate::components::dashboard::application::advanced::ServiceData;
use crate::components::dashboard::application::advanced::form::{self, OnError};

pub struct LabelsForm {
    service: Entity<ServiceData>,
    labels: KvRows,
    pending: bool,
}

impl LabelsForm {
    pub fn new(service: Entity<ServiceData>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut labels = KvRows::new(("com.example.app.name", "my-app"));
        let current = service.read(cx).field("labelsSwarm").cloned();
        labels.reset_from(current.as_ref(), window, cx);
        Self {
            service,
            labels,
            pending: false,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let object = self.labels.to_object(cx);
        // "If no labels, send null to clear the database"
        let value = if object.is_empty() { Value::Null } else { Value::Object(object) };
        self.pending = true;
        cx.notify();
        save(
            &self.service,
            "labelsSwarm",
            value,
            ("Labels updated successfully", OnError::Toast("Error updating labels")),
            window,
            cx,
            |this, _| this.pending = false,
        );
    }
}

/// Filas `flex gap-2` de clave + valor + "Remove".
pub fn kv_rows<T: 'static>(
    rows: &KvRows,
    prefix: &'static str,
    cx: &Context<T>,
    on_remove: impl Fn(&mut T, usize) + Clone + 'static,
) -> Vec<AnyElement> {
    rows.rows
        .iter()
        .enumerate()
        .map(|(ix, (k, v))| {
            let on_remove = on_remove.clone();
            div()
                .flex()
                .gap_2()
                .child(div().flex_1().child(form::input(k)))
                .child(div().flex_1().child(form::input(v)))
                .child(remove_button((prefix, ix)).on_click(cx.listener(move |this, _, _, cx| {
                    on_remove(this, ix);
                    cx.notify();
                })))
                .into_any_element()
        })
        .collect()
}

impl Render for LabelsForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = kv_rows(&self.labels, "label-remove", cx, |this: &mut Self, ix| {
            if ix < this.labels.rows.len() {
                this.labels.rows.remove(ix);
            }
        });
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(form::label("Labels"))
                    .child(form::description("Add key-value labels to your service"))
                    .child(
                        div().flex().flex_col().gap_2().mt_2().children(rows).child(div().child(
                            add_button("label-add", "Add Label").on_click(cx.listener(|this, _, window, cx| {
                                this.labels.push("", "", window, cx);
                                cx.notify();
                            })),
                        )),
                    ),
            )
            .child(actions(
                "Save Labels",
                self.pending,
                cx,
                |this: &mut Self, _, _| this.labels.rows.clear(),
                |this, window, cx| this.submit(window, cx),
            ))
    }
}
