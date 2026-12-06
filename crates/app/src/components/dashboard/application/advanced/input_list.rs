//! ≈ os `useFieldArray` dos formularios de `advanced/` (`Test`, `Constraints`, `args`...):
//! lista editable de textos cun `<Input>` por elemento.

use gpui_kit::component::input::InputState;
use gpui_kit::*;

use crate::components::ui::form;

/// Lista editable de textos (`Test`, `Constraints`, `args`...): un input por elemento.
pub struct InputList {
    pub rows: Vec<Entity<InputState>>,
    placeholders: (&'static str, &'static str),
}

impl InputList {
    /// `placeholders`: o do primeiro elemento e o dos seguintes.
    pub fn new(placeholders: (&'static str, &'static str)) -> Self {
        Self {
            rows: Vec::new(),
            placeholders,
        }
    }

    fn placeholder(&self, index: usize) -> &'static str {
        if index == 0 { self.placeholders.0 } else { self.placeholders.1 }
    }

    pub fn push(&mut self, value: &str, window: &mut Window, cx: &mut App) {
        let state = form::input_state(self.placeholder(self.rows.len()), window, cx);
        form::set_value(&state, value.to_string(), window, cx);
        self.rows.push(state);
    }

    pub fn reset(&mut self, values: &[String], window: &mut Window, cx: &mut App) {
        self.rows.clear();
        for v in values {
            self.push(v, window, cx);
        }
    }

    pub fn remove(&mut self, index: usize) {
        if index < self.rows.len() {
            self.rows.remove(index);
        }
    }

    pub fn values(&self, cx: &App) -> Vec<String> {
        self.rows.iter().map(|s| form::value(s, cx)).collect()
    }
}
