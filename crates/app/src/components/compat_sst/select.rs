//! ≈ `components/ui/select.tsx` (`<SelectItem>`): opción para os `Select` de gpui-kit.

use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::*;

/// Opción: título visible, valor e texto no que busca o filtro.
#[derive(Clone)]
pub struct SelectOption {
    pub title: SharedString,
    pub value: String,
    pub search: String,
}

impl SelectOption {
    pub fn new(title: impl Into<SharedString>, value: impl Into<String>) -> Self {
        let title = title.into();
        Self {
            search: title.to_lowercase(),
            title,
            value: value.into(),
        }
    }

    /// Engade texto extra á busca (p.ex. rexión e nome longo dunha zona horaria).
    pub fn searchable(mut self, extra: &str) -> Self {
        self.search = format!("{} {}", self.search, extra.to_lowercase());
        self
    }

    pub fn value_str(&self) -> &str {
        &self.value
    }
}

impl SearchableListItem for SelectOption {
    type Value = String;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn value(&self) -> &String {
        &self.value
    }

    fn matches(&self, query: &str) -> bool {
        self.search.contains(&query.to_lowercase())
    }
}
