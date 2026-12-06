//! ≈ `swarm-forms/placement-form.tsx` (`placementSwarm`).

use gpui_kit::component::input::InputState;
use gpui_kit::*;
use serde_json::{Map, Value, json};

use super::{actions, add_button, remove_button, save};
use crate::components::dashboard::application::advanced::input_list::InputList;
use crate::components::dashboard::application::advanced::{ServiceData, json_number_text, parse_number};
use crate::components::ui::form;
use crate::utils::api::OnError;

pub struct PlacementForm {
    service: Entity<ServiceData>,
    constraints: InputList,
    preferences: InputList,
    max_replicas: Entity<InputState>,
    max_replicas_error: Option<SharedString>,
    /// `Platforms`: `(Architecture, OS)`.
    platforms: Vec<(Entity<InputState>, Entity<InputState>)>,
    pending: bool,
}

fn strings(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default()
}

impl PlacementForm {
    pub fn new(service: Entity<ServiceData>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            service,
            constraints: InputList::new(("node.role==manager", "node.role==manager")),
            preferences: InputList::new(("node.labels.region", "node.labels.region")),
            max_replicas: form::input_state("10", window, cx),
            max_replicas_error: None,
            platforms: Vec::new(),
            pending: false,
        };
        let current = this.service.read(cx).field("placementSwarm").cloned();
        if let Some(placement) = current {
            this.fill(Some(&placement), window, cx);
        }
        this
    }

    fn push_platform(&mut self, arch: &str, os: &str, window: &mut Window, cx: &mut Context<Self>) {
        let a = form::input_state("amd64", window, cx);
        let o = form::input_state("linux", window, cx);
        form::set_value(&a, arch.to_string(), window, cx);
        form::set_value(&o, os.to_string(), window, cx);
        self.platforms.push((a, o));
    }

    fn fill(&mut self, placement: Option<&Value>, window: &mut Window, cx: &mut Context<Self>) {
        let get = |k: &str| placement.and_then(|p| p.get(k));
        self.constraints.reset(&strings(get("Constraints")), window, cx);
        let prefs: Vec<String> = get("Preferences")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|p| {
                        p.pointer("/Spread/SpreadDescriptor")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string()
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.preferences.reset(&prefs, window, cx);
        form::set_value(&self.max_replicas, json_number_text(get("MaxReplicas")), window, cx);
        let platforms: Vec<(String, String)> = get("Platforms")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|p| {
                        let s = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
                        (s("Architecture"), s("OS"))
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.platforms.clear();
        for (a, o) in platforms {
            self.push_platform(&a, &o, window, cx);
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let max_replicas = match parse_number(&form::value(&self.max_replicas, cx)) {
            Ok(n) => n,
            Err(e) => {
                self.max_replicas_error = Some(e);
                cx.notify();
                return;
            }
        };
        self.max_replicas_error = None;
        let constraints = self.constraints.values(cx);
        let preferences = self.preferences.values(cx);
        let platforms: Vec<Value> = self
            .platforms
            .iter()
            .map(|(a, o)| json!({ "Architecture": form::value(a, cx), "OS": form::value(o, cx) }))
            .collect();

        let has_any = !constraints.is_empty() || !preferences.is_empty() || !platforms.is_empty() || max_replicas.is_some();
        let value = if has_any {
            let mut object = Map::new();
            object.insert("Constraints".into(), constraints.into());
            object.insert(
                "Preferences".into(),
                preferences
                    .into_iter()
                    .map(|p| json!({ "Spread": { "SpreadDescriptor": p } }))
                    .collect::<Vec<_>>()
                    .into(),
            );
            if let Some(n) = max_replicas {
                object.insert("MaxReplicas".into(), n);
            }
            object.insert("Platforms".into(), platforms.into());
            Value::Object(object)
        } else {
            Value::Null
        };
        self.pending = true;
        cx.notify();
        save(
            &self.service,
            "placementSwarm",
            value,
            ("Placement updated successfully", OnError::Toast("Error updating placement")),
            window,
            cx,
            |this, _| this.pending = false,
        );
    }

    fn list_section(
        &self,
        (id, label, desc, add_label): (&'static str, &'static str, &'static str, &'static str),
        rows: Vec<AnyElement>,
        on_add: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &Context<Self>,
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(form::label(label))
            .child(form::description(desc))
            .child(
                div().flex().flex_col().gap_2().mt_2().children(rows).child(
                    div().child(add_button(id, add_label).on_click(cx.listener(move |this, _, window, cx| {
                        on_add(this, window, cx);
                        cx.notify();
                    }))),
                ),
            )
    }
}

impl Render for PlacementForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let input_rows = |list: &InputList, prefix: &'static str, cx: &Context<Self>, which: u8| -> Vec<AnyElement> {
            list.rows
                .iter()
                .enumerate()
                .map(|(ix, state)| {
                    div()
                        .flex()
                        .gap_2()
                        .child(div().flex_1().child(form::input(state)))
                        .child(remove_button((prefix, ix)).on_click(cx.listener(move |this, _, _, cx| {
                            if which == 0 {
                                this.constraints.remove(ix);
                            } else {
                                this.preferences.remove(ix);
                            }
                            cx.notify();
                        })))
                        .into_any_element()
                })
                .collect()
        };
        let constraint_rows = input_rows(&self.constraints, "constraint-remove", cx, 0);
        let preference_rows = input_rows(&self.preferences, "preference-remove", cx, 1);
        let platform_rows: Vec<AnyElement> = self
            .platforms
            .iter()
            .enumerate()
            .map(|(ix, (a, o))| {
                div()
                    .flex()
                    .gap_2()
                    .child(div().flex_1().child(form::input(a)))
                    .child(div().flex_1().child(form::input(o)))
                    .child(remove_button(("platform-remove", ix)).on_click(cx.listener(move |this, _, _, cx| {
                        if ix < this.platforms.len() {
                            this.platforms.remove(ix);
                        }
                        cx.notify();
                    })))
                    .into_any_element()
            })
            .collect();

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.list_section(
                (
                    "constraint-add",
                    "Constraints",
                    "Placement constraints (e.g., \"node.role==manager\")",
                    "Add Constraint",
                ),
                constraint_rows,
                |this, window, cx| this.constraints.push("", window, cx),
                cx,
            ))
            .child(self.list_section(
                (
                    "preference-add",
                    "Preferences",
                    "Spread preferences for task distribution (e.g., \"node.labels.region\")",
                    "Add Preference",
                ),
                preference_rows,
                |this, window, cx| this.preferences.push("", window, cx),
                cx,
            ))
            .child(form::field_described(
                "Max Replicas",
                "Maximum number of replicas per node",
                form::input(&self.max_replicas),
                self.max_replicas_error.clone(),
            ))
            .child(self.list_section(
                ("platform-add", "Platforms", "Target platforms for task scheduling", "Add Platform"),
                platform_rows,
                |this, window, cx| this.push_platform("", "", window, cx),
                cx,
            ))
            .child(actions(
                "Save Placement",
                self.pending,
                cx,
                |this: &mut Self, window, cx| {
                    this.max_replicas_error = None;
                    this.fill(None, window, cx);
                },
                |this, window, cx| this.submit(window, cx),
            ))
    }
}
