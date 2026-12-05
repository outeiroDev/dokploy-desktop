//! `<Select>` de formulario dentro de diálogos: o `Select` de gpui-kit (pinta o menú por
//! riba do diálogo) con opcións `(valor, etiqueta)` como os `<SelectItem value>` de Dokploy.

use gpui_kit::component::IndexPath;
use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::component::select::{Select, SelectState};
use gpui_kit::*;

/// Un `<SelectItem value>`.
#[derive(Clone)]
pub struct Opt {
    value: String,
    title: SharedString,
    /// Texto no que busca o filtro (o título en minúsculas e, se cadra, algo máis).
    search: String,
}

impl Opt {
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

impl SearchableListItem for Opt {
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

pub type State = SelectState<Vec<Opt>>;
pub type Event = gpui_kit::component::select::SelectEvent<Vec<Opt>>;

fn opts<V: Into<String>, L: Into<SharedString>>(options: impl IntoIterator<Item = (V, L)>) -> Vec<Opt> {
    options
        .into_iter()
        .map(|(value, title)| Opt::new(title, value))
        .collect()
}

/// Estado co valor inicial `value` (baleiro = placeholder).
pub fn state<V: Into<String>, L: Into<SharedString>>(
    value: &str,
    options: impl IntoIterator<Item = (V, L)>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<State> {
    let options = opts(options);
    let selected = options.iter().position(|o| o.value == value).map(|ix| IndexPath::default().row(ix));
    cx.new(|cx| SelectState::new(options, selected, window, cx))
}

/// Valor escollido (`""` se non hai).
pub fn value(state: &Entity<State>, cx: &App) -> String {
    state.read(cx).selected_value().cloned().unwrap_or_default()
}

/// `form.setValue`: escolle `value` sen emitir eventos.
pub fn set_value(state: &Entity<State>, value: &str, window: &mut Window, cx: &mut App) {
    let value = value.to_string();
    state.update(cx, |s, cx| s.set_selected_value(&value, window, cx));
}

pub fn set_options<V: Into<String>, L: Into<SharedString>>(
    state: &Entity<State>,
    options: impl IntoIterator<Item = (V, L)>,
    window: &mut Window,
    cx: &mut App,
) {
    let options = opts(options);
    state.update(cx, |s, cx| s.set_items(options, window, cx));
}

/// `<SelectTrigger><SelectValue placeholder /></SelectTrigger>`
pub fn select(state: &Entity<State>, placeholder: &'static str) -> Select<Vec<Opt>> {
    Select::new(state).placeholder(placeholder)
}
