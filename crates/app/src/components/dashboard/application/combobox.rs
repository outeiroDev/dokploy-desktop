//! ≈ `components/ui/popover.tsx` + `command.tsx` dos selectores de repositorio e rama (e o de servidores de
//! monitorización): botón `outline` que abre unha lista con buscador. O estado (opcións,
//! texto do botón, avisos) decídeo a vista pai.

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::dropdown_menu;
use crate::components::ui::form;
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};

pub enum ComboboxEvent {
    Select(SharedString),
}

/// Opción: valor, texto e texto secundario (`text-muted-foreground text-xs`).
#[derive(Clone)]
pub struct ComboOption {
    pub value: SharedString,
    pub label: SharedString,
    pub detail: Option<SharedString>,
}

/// Botón `variant="outline" w-full justify-between` que abre unha lista con buscador.
pub struct Combobox {
    options: Vec<ComboOption>,
    selected: Option<SharedString>,
    /// Texto do botón (o pai decide: "Select repository", "Loading....", o nome...).
    trigger: SharedString,
    /// Aviso enriba da lista ("Select a repository", "Loading Branches....").
    notice: Option<SharedString>,
    empty: SharedString,
    search: Entity<InputState>,
    open: bool,
    /// O clic fóra pecha antes do clic do disparador (igual que en `ui::select`).
    closed_at: Option<std::time::Instant>,
    _sub: Subscription,
}

impl EventEmitter<ComboboxEvent> for Combobox {}

impl Combobox {
    pub fn new(search_placeholder: &str, empty: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = form::input_state(search_placeholder.to_string(), window, cx);
        let sub = cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        Self {
            options: Vec::new(),
            selected: None,
            trigger: SharedString::default(),
            notice: None,
            empty: SharedString::from(empty.to_string()),
            search,
            open: false,
            closed_at: None,
            _sub: sub,
        }
    }

    pub fn set_options(&mut self, options: Vec<ComboOption>, cx: &mut Context<Self>) {
        self.options = options;
        cx.notify();
    }

    pub fn set_selected(&mut self, selected: Option<SharedString>, cx: &mut Context<Self>) {
        self.selected = selected;
        cx.notify();
    }

    pub fn set_trigger(&mut self, trigger: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.trigger = trigger.into();
        cx.notify();
    }

    pub fn set_notice(&mut self, notice: Option<SharedString>, cx: &mut Context<Self>) {
        self.notice = notice;
        cx.notify();
    }
}

impl Render for Combobox {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let trigger = div()
            .id("combobox-trigger")
            .flex()
            .items_center()
            .justify_between()
            .w_full()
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
            .on_click(cx.listener(|this, _, _, cx| {
                let just_closed = this
                    .closed_at
                    .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(200));
                this.open = !this.open && !just_closed;
                cx.notify();
            }))
            .child(div().min_w_0().truncate().child(self.trigger.clone()))
            .child(icon(Lucide::ChevronsUpDown).ml_2().opacity(0.5));

        let menu = self.open.then(|| {
            let query = self.search.read(cx).value().to_lowercase();
            let filtered: Vec<ComboOption> = self
                .options
                .iter()
                .filter(|o| {
                    query.is_empty()
                        || o.label.to_lowercase().contains(&query)
                        || o.value.to_lowercase().contains(&query)
                })
                .cloned()
                .collect();
            let empty = filtered.is_empty() && self.notice.is_none();
            let items = filtered.into_iter().enumerate().map(|(i, option)| {
                let selected = self.selected.as_ref() == Some(&option.value);
                let value = option.value.clone();
                dropdown_menu::item(("combo-item", i))
                    .py_1p5()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open = false;
                        cx.emit(ComboboxEvent::Select(value.clone()));
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .gap_2()
                            .child(div().truncate().child(option.label.clone()))
                            .when_some(option.detail.clone(), |el, d| {
                                el.child(div().text_xs().text_color(color::muted_foreground()).child(d))
                            }),
                    )
                    .child(icon(Lucide::Check).ml_auto().opacity(if selected { 1. } else { 0. }))
            });
            let content = dropdown_menu::content()
                .id("combobox-content")
                .w(px(420.))
                .p_0()
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.open = false;
                    this.closed_at = Some(std::time::Instant::now());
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
                        .child(icon(Lucide::Search).opacity(0.5))
                        .child(
                            div().flex_1().child(
                                Input::new(&self.search).h_9().appearance(false).text_sm(),
                            ),
                        ),
                )
                .when_some(self.notice.clone(), |el, notice| {
                    el.child(
                        div()
                            .py_6()
                            .text_center()
                            .text_sm()
                            .text_color(color::muted_foreground())
                            .child(notice),
                    )
                })
                .when(empty, |el| el.child(div().py_6().text_center().text_sm().child(self.empty.clone())))
                .child(
                    div()
                        .id("combobox-list")
                        .flex()
                        .flex_col()
                        .p_1()
                        .max_h(px(384.))
                        .overflow_y_scroll()
                        .children(items),
                );
            dropdown_menu::popover_below(false, content)
        });

        div().relative().w_full().child(trigger).children(menu)
    }
}
