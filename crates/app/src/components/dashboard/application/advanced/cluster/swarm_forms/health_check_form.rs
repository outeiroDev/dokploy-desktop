//! ≈ `swarm-forms/health-check-form.tsx` (`healthCheckSwarm`) co
//! `normalizeSwarmHealthCheck` de `packages/server/src/utils/docker/health-check.ts`.

use std::collections::HashMap;

use gpui_kit::component::input::InputState;
use gpui_kit::*;
use serde_json::{Map, Value};

use super::{actions, add_button, remove_button, save};
use crate::components::dashboard::application::advanced::input_list::InputList;
use crate::components::dashboard::application::advanced::{ServiceData, json_number_text, parse_number};
use crate::components::ui::form;
use crate::utils::api::OnError;

const NUMBERS: &[(&str, &str, &str, &str)] = &[
    (
        "Interval",
        "Interval (nanoseconds)",
        "Time between health checks (e.g., 10000000000 for 10 seconds)",
        "10000000000",
    ),
    ("Timeout", "Timeout (nanoseconds)", "Maximum time to wait for health check response", "10000000000"),
    (
        "StartPeriod",
        "Start Period (nanoseconds)",
        "Initial grace period before health checks begin",
        "10000000000",
    ),
    (
        "Retries",
        "Retries",
        "Number of consecutive failures needed to consider container unhealthy",
        "3",
    ),
];

/// `normalizeSwarmHealthCheckTest`
pub fn normalize_test(test: &[String]) -> Result<Option<Vec<String>>, String> {
    const INVALID_JSON: &str = "Health check Test must be a JSON array of strings";
    if test.is_empty() {
        return Ok(None);
    }
    if test.len() == 1 {
        let value = test[0].trim();
        if value.is_empty() {
            return Ok(None);
        }
        if value.starts_with('[') {
            return match serde_json::from_str::<Value>(value) {
                Ok(Value::Array(items)) => {
                    let strings: Option<Vec<String>> = items.iter().map(|i| i.as_str().map(str::to_string)).collect();
                    match strings {
                        Some(s) => normalize_test(&s),
                        None => Err(INVALID_JSON.into()),
                    }
                }
                Ok(_) => Err(INVALID_JSON.into()),
                // As expresións `[ ... ]` de POSIX son comandos de shell, non JSON.
                Err(_) if is_posix_test(value) => Ok(Some(vec!["CMD-SHELL".into(), value.into()])),
                Err(_) => Err(INVALID_JSON.into()),
            };
        }
        let instruction = value.to_uppercase();
        if instruction == "NONE" {
            return Ok(Some(vec!["NONE".into()]));
        }
        if instruction == "CMD" || instruction == "CMD-SHELL" {
            return Err(format!("{instruction} health checks require a command"));
        }
        return Ok(Some(vec!["CMD-SHELL".into(), value.into()]));
    }

    let instruction = test[0].trim().to_uppercase();
    if !["CMD", "CMD-SHELL", "NONE"].contains(&instruction.as_str()) {
        return Err("Health check Test must begin with CMD, CMD-SHELL, or NONE".into());
    }
    let has_command = test[1..].iter().any(|c| !c.trim().is_empty());
    if instruction == "NONE" {
        if has_command {
            return Err("NONE cannot be combined with another health check command".into());
        }
        return Ok(Some(vec!["NONE".into()]));
    }
    if !has_command {
        return Err(format!("{instruction} health checks require a command"));
    }
    let mut out = vec![instruction];
    out.extend(test[1..].iter().cloned());
    Ok(Some(out))
}

/// `/^\[\s+[^,\r\n]+\s+\]$/`
fn is_posix_test(value: &str) -> bool {
    let Some(inner) = value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) else {
        return false;
    };
    let starts_ws = inner.starts_with(char::is_whitespace);
    let ends_ws = inner.ends_with(char::is_whitespace);
    let core = inner.trim();
    starts_ws && ends_ws && !core.is_empty() && !core.contains([',', '\r', '\n'])
}

pub struct HealthCheckForm {
    service: Entity<ServiceData>,
    test: InputList,
    numbers: Vec<Entity<InputState>>,
    errors: HashMap<&'static str, SharedString>,
    pending: bool,
}

impl HealthCheckForm {
    pub fn new(service: Entity<ServiceData>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let numbers = NUMBERS.iter().map(|(_, _, _, p)| form::input_state(*p, window, cx)).collect();
        let mut this = Self {
            service,
            test: InputList::new(("CMD-SHELL", "curl -f http://localhost:3000/health")),
            numbers,
            errors: HashMap::new(),
            pending: false,
        };
        let current = this.service.read(cx).field("healthCheckSwarm").cloned();
        if let Some(hc) = current {
            this.fill(Some(&hc), window, cx);
        }
        this
    }

    fn fill(&mut self, hc: Option<&Value>, window: &mut Window, cx: &mut Context<Self>) {
        let test: Vec<String> = hc
            .and_then(|h| h.get("Test"))
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default();
        self.test.reset(&test, window, cx);
        for ((key, ..), state) in NUMBERS.iter().zip(&self.numbers) {
            form::set_value(state, json_number_text(hc.and_then(|h| h.get(*key))), window, cx);
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.errors.clear();
        let mut options = Map::new();
        for ((key, ..), state) in NUMBERS.iter().zip(&self.numbers) {
            match parse_number(&form::value(state, cx)) {
                Ok(Some(n)) => {
                    options.insert((*key).into(), n);
                }
                Ok(None) => {}
                Err(e) => {
                    self.errors.insert(key, e);
                }
            }
        }
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }
        // `normalizeSwarmHealthCheck`: un erro aquí vai ao toast, como en Dokploy.
        let test = match normalize_test(&self.test.values(cx)) {
            Ok(test) => test,
            Err(err) => {
                crate::components::ui::sonner::error(err, cx);
                return;
            }
        };
        let value = if test.is_none() && options.is_empty() {
            Value::Null
        } else {
            if let Some(test) = test {
                options.insert("Test".into(), test.into());
            }
            Value::Object(options)
        };
        self.pending = true;
        cx.notify();
        save(
            &self.service,
            "healthCheckSwarm",
            value,
            ("Health check updated successfully", OnError::Message),
            window,
            cx,
            |this, _| this.pending = false,
        );
    }
}

impl Render for HealthCheckForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.test.rows.iter().enumerate().map(|(ix, state)| {
            div().flex().gap_2().child(div().flex_1().child(form::input(state))).child(
                remove_button(("hc-remove", ix)).on_click(cx.listener(move |this, _, _, cx| {
                    this.test.remove(ix);
                    cx.notify();
                })),
            )
        });
        let numbers = NUMBERS.iter().zip(&self.numbers).map(|((key, label, desc, _), state)| {
            form::field_described(label, desc, form::input(state), self.errors.get(key).cloned())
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
                    .child(form::label("Test Commands"))
                    .child(form::description(
                        "Add one array item per field, paste a JSON array into one field, or enter a single shell command. Example: [\"CMD-SHELL\", \"curl -f http://localhost:3000/health\"]",
                    ))
                    .child(
                        div().flex().flex_col().gap_2().mt_2().children(rows).child(
                            div().child(add_button("hc-add", "Add Command").on_click(cx.listener(
                                |this, _, window, cx| {
                                    this.test.push("", window, cx);
                                    cx.notify();
                                },
                            ))),
                        ),
                    ),
            )
            .children(numbers)
            .child(actions(
                "Save Health Check",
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

#[cfg(test)]
mod tests {
    use super::normalize_test;

    fn v(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn same_rules_as_dokploy() {
        assert_eq!(normalize_test(&[]), Ok(None));
        assert_eq!(normalize_test(&v(&["  "])), Ok(None));
        assert_eq!(normalize_test(&v(&["curl -f x"])), Ok(Some(v(&["CMD-SHELL", "curl -f x"]))));
        assert_eq!(normalize_test(&v(&["none"])), Ok(Some(v(&["NONE"]))));
        assert!(normalize_test(&v(&["CMD"])).is_err());
        assert_eq!(
            normalize_test(&v(&[r#"["CMD", "true"]"#])),
            Ok(Some(v(&["CMD", "true"])))
        );
        assert_eq!(
            normalize_test(&v(&["[ -f /tmp/ok ]"])),
            Ok(Some(v(&["CMD-SHELL", "[ -f /tmp/ok ]"])))
        );
        assert!(normalize_test(&v(&["[1, 2]"])).is_err());
        assert_eq!(normalize_test(&v(&["cmd-shell", "curl x"])), Ok(Some(v(&["CMD-SHELL", "curl x"]))));
        assert!(normalize_test(&v(&["RUN", "x"])).is_err());
        assert!(normalize_test(&v(&["NONE", "x"])).is_err());
    }
}
