//! `Popover` + `Command` de shadcn como selector con busca (o "Select Destination" e o
//! "Search Backup Files" dos backups). A busca pode filtrar localmente as opcións ou
//! emitir `ComboboxEvent::Search` para que a vista pai as pida ao servidor.

use std::time::{Duration, Instant};

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};

/// Un `CommandItem`.
#[derive(Clone, Default)]
pub struct ComboItem {
    pub value: SharedString,
    pub label: SharedString,
    /// Segunda liña (`text-xs text-muted-foreground`).
    pub detail: Option<SharedString>,
    /// Icona `Lock` diante (ficheiros `.bin` cifrados).
    pub locked: bool,
}

pub enum ComboboxEvent {
    /// Escolleuse unha opción.
    Select(SharedString),
    /// Cambiou o texto da busca (só se `local_filter` é `false`).
    Search,
}

pub struct Combobox {
    items: Vec<ComboItem>,
    value: SharedString,
    placeholder: SharedString,
    empty_text: SharedString,
    width: Pixels,
    search: Entity<InputState>,
    local_filter: bool,
    loading: Option<SharedString>,
    open: bool,
    closed_at: Option<Instant>,
    _sub: Subscription,
}

impl EventEmitter<ComboboxEvent> for Combobox {}

impl Combobox {
    pub fn new(
        placeholder: &'static str,
        search_placeholder: &'static str,
        empty_text: &'static str,
        width: f32,
        local_filter: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(search_placeholder));
        let sub = cx.subscribe(&search, |this, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                if !this.local_filter {
                    cx.emit(ComboboxEvent::Search);
                }
                cx.notify();
            }
        });
        Self {
            items: Vec::new(),
            value: SharedString::default(),
            placeholder: placeholder.into(),
            empty_text: empty_text.into(),
            width: px(width),
            search,
            local_filter,
            loading: None,
            open: false,
            closed_at: None,
            _sub: sub,
        }
    }

    pub fn set_items(&mut self, items: Vec<ComboItem>, cx: &mut Context<Self>) {
        self.items = items;
        cx.notify();
    }

    /// Texto que se pinta mentres cargan as opcións (`None` = xa cargadas).
    pub fn set_loading(&mut self, loading: Option<&'static str>, cx: &mut Context<Self>) {
        self.loading = loading.map(Into::into);
        cx.notify();
    }

    pub fn set_empty_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.empty_text = text.into();
        cx.notify();
    }

    pub fn value(&self) -> &SharedString {
        &self.value
    }

    pub fn set_value(&mut self, value: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.value = value.into();
        cx.notify();
    }

    pub fn search_query(&self, cx: &App) -> String {
        self.search.read(cx).value().to_string()
    }

    pub fn set_search(&mut self, query: String, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |s, cx| s.set_value(query, window, cx));
    }

    /// Etiqueta do valor actual, se está entre as opcións.
    fn selected_label(&self) -> Option<SharedString> {
        if self.value.is_empty() {
            return None;
        }
        Some(
            self.items
                .iter()
                .find(|i| i.value == self.value)
                .map_or_else(|| self.value.clone(), |i| i.label.clone()),
        )
    }
}

impl Render for Combobox {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = self.selected_label();
        let is_placeholder = label.is_none();
        let trigger = div()
            .id("combobox-trigger")
            .flex()
            .items_center()
            .justify_between()
            .gap_1p5()
            .w(self.width)
            .h_10()
            .px_4()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::input())
            .bg(color::alpha(color::input(), if self.open { 0.5 } else { 0.3 }))
            .hover(|s| s.bg(color::alpha(color::input(), 0.5)))
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .on_click(cx.listener(|this, _, window, cx| {
                let just_closed = this.closed_at.is_some_and(|t| t.elapsed() < Duration::from_millis(200));
                this.open = !this.open && !just_closed;
                if this.open {
                    this.search.update(cx, |s, cx| s.focus(window, cx));
                }
                cx.notify();
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(is_placeholder, |el| el.text_color(color::muted_foreground()))
                    .child(label.unwrap_or_else(|| self.placeholder.clone())),
            )
            .child(icon(Lucide::ChevronsUpDown).ml_2().flex_shrink_0().opacity(0.5));

        let menu = self.open.then(|| {
            let query = self.search.read(cx).value().to_lowercase();
            let visible: Vec<ComboItem> = self
                .items
                .iter()
                .filter(|i| !self.local_filter || query.is_empty() || i.label.to_lowercase().contains(&query))
                .cloned()
                .collect();
            let status = |text: SharedString| {
                div()
                    .py_6()
                    .text_center()
                    .text_sm()
                    .text_color(color::muted_foreground())
                    .child(text)
            };
            let body = if let Some(loading) = self.loading.clone() {
                status(loading).into_any_element()
            } else if visible.is_empty() {
                status(self.empty_text.clone()).into_any_element()
            } else {
                div()
                    .id("combobox-list")
                    .flex()
                    .flex_col()
                    .max_h(px(256.))
                    .overflow_y_scroll()
                    .p_1()
                    .children(visible.into_iter().enumerate().map(|(ix, item)| {
                        let selected = item.value == self.value;
                        let value = item.value.clone();
                        div()
                            .id(("combobox-item", ix))
                            .flex()
                            .items_start()
                            .gap_2()
                            .px_2()
                            .py_1p5()
                            .rounded(radius::md())
                            .text_sm()
                            .cursor_pointer()
                            .hover(|s| s.bg(color::secondary()))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.value = value.clone();
                                this.open = false;
                                cx.emit(ComboboxEvent::Select(value.clone()));
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .when(item.locked, |el| {
                                                el.child(icon(Lucide::Lock).size_3p5().text_color(color::muted_foreground()))
                                            })
                                            .child(div().min_w_0().whitespace_normal().child(item.label.clone())),
                                    )
                                    .when_some(item.detail.clone(), |el, d| {
                                        el.child(div().text_xs().text_color(color::muted_foreground()).child(d))
                                    }),
                            )
                            .child(icon(Lucide::Check).mt_0p5().flex_shrink_0().opacity(if selected { 1. } else { 0. }))
                    }))
                    .into_any_element()
            };
            let content = div()
                .id("combobox-content")
                .flex()
                .flex_col()
                .w(self.width)
                .rounded(radius::lg())
                .bg(color::card())
                .text_color(color::foreground())
                .shadow_md()
                .border_1()
                .border_color(color::alpha(color::foreground(), 0.1))
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.open = false;
                    this.closed_at = Some(Instant::now());
                    cx.notify();
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .border_b_1()
                        .border_color(color::border())
                        .child(icon(Lucide::Search).text_color(color::muted_foreground()).opacity(0.5))
                        .child(Input::new(&self.search).appearance(false).h_9().text_sm()),
                )
                .child(body);
            // Coma `popover_below`, pero coa prioridade dos popups de gpui-kit para quedar
            // por riba dos diálogos onde se usa.
            div().absolute().top_full().left_0().size_0().child(
                deferred(
                    anchored()
                        .anchor(Anchor::TopLeft)
                        .snap_to_window_with_margin(px(8.))
                        .child(div().mt_1().child(content)),
                )
                .with_priority(gpui_kit::base::POPUP_PRIORITY),
            )
        });
        div().relative().child(trigger).children(menu)
    }
}
