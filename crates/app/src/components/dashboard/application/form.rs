//! Pezas de formulario que repiten as pestanas da aplicación (`components/ui/form.tsx`,
//! `Popover` + `Command` dos selectores de repositorio, as listas de "Watch Paths"...).
//! Primitivas locais desta feature: non substitúen ningunha de `components/ui`.

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{dropdown_menu, switch};
use crate::globals::{color, radius};

/// `FormLabel`: `text-sm font-medium`.
pub fn label(text: impl Into<SharedString>) -> Div {
    div().text_sm().font_weight(FontWeight::MEDIUM).child(text.into())
}

/// `FormDescription`: `text-sm text-muted-foreground`.
pub fn description(text: impl IntoElement) -> Div {
    div().text_sm().text_color(color::muted_foreground()).child(text)
}

/// `FormMessage`: `text-sm font-medium text-destructive`.
pub fn message(text: impl Into<SharedString>) -> Div {
    div()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(color::destructive())
        .child(text.into())
}

/// `FormItem`: `grid gap-2`.
pub fn item() -> Div {
    div().flex().flex_col().gap_2().min_w_0()
}

/// `<Input>` de shadcn (`h-10 rounded-lg border-input bg-input/30 px-3 text-sm`), a todo o ancho.
pub fn text_input(state: &Entity<InputState>) -> Input {
    Input::new(state)
        .h_10()
        .w_full()
        .rounded(radius::lg())
        .border_color(color::input())
        .bg(color::alpha(color::input(), 0.3))
        .text_sm()
}

/// Campo de texto con etiqueta e mensaxe de erro.
pub fn text_field(title: impl Into<SharedString>, state: &Entity<InputState>, error: Option<&str>) -> Div {
    item()
        .child(label(title))
        .child(text_input(state))
        .when_some(error.map(str::to_string), |el, e| el.child(message(e)))
}

/// Estado dun campo de texto (`placeholder`).
pub fn input_state(placeholder: &str, window: &mut Window, cx: &mut App) -> Entity<InputState> {
    let placeholder = SharedString::from(placeholder.to_string());
    cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
}

/// Pon un valor nun campo (sen emitir `Change`).
pub fn set_input(state: &Entity<InputState>, value: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    let value: SharedString = value.into();
    state.update(cx, |s, cx| s.set_value(value, window, cx));
}

/// Valor dun campo, sen espazos nos extremos.
pub fn input_value(state: &Entity<InputState>, cx: &App) -> String {
    state.read(cx).value().trim().to_string()
}

/// `HelpCircle` co texto nun tooltip (`size-4 text-muted-foreground`).
pub fn help(id: impl Into<ElementId>, text: &'static str) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .cursor_pointer()
        .text_color(color::muted_foreground())
        .hover(|s| s.text_color(color::foreground()))
        .child(icon(Lucide::CircleQuestionMark))
        .tooltip(move |window, cx| Tooltip::new(text).build(window, cx))
}

/// `FormItem className="flex flex-row items-center justify-between p-3 border rounded-lg shadow-xs"`
/// cun `Switch` á dereita.
pub fn switch_row(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    desc: impl IntoElement,
    checked: bool,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .p_3()
        .rounded(radius::lg())
        .border_1()
        .border_color(color::border())
        .shadow_sm()
        .child(div().flex().flex_col().gap_0p5().child(label(title)).child(description(desc)))
        .child(switch::switch(id, checked, disabled, on_click))
}

/// Variante de `switch_row` máis grande (`rounded-lg border p-4`, título `text-base`).
pub fn switch_card(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    desc: impl IntoElement,
    checked: bool,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .p_4()
        .rounded(radius::lg())
        .border_1()
        .border_color(color::border())
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(div().text_base().font_weight(FontWeight::MEDIUM).child(title.into()))
                .child(description(desc)),
        )
        .child(switch::switch(id, checked, disabled, on_click))
}

/// Cabeceira das tarxetas de provedor e build type: título, descrición e icona á dereita.
pub fn section_header(title: &'static str, subtitle: &'static str, glyph: Lucide) -> Div {
    div()
        .flex()
        .items_start()
        .justify_between()
        .p_6()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(div().text_base().font_weight(FontWeight::MEDIUM).child(title))
                .child(description(subtitle)),
        )
        .child(icon(glyph).size_6().text_color(color::muted_foreground()))
}

// --- Lista editable ("Watch Paths", "Preview Labels") ---

pub enum ListEvent {
    Changed,
}

/// Badges cos valores + campo para engadir (Enter ou botón).
pub struct ListInput {
    id: SharedString,
    items: Vec<String>,
    input: Entity<InputState>,
    /// `true`: botón `size="icon"` con `Plus`; `false`: botón secundario "Add".
    icon_button: bool,
    _sub: Subscription,
}

impl EventEmitter<ListEvent> for ListInput {}

impl ListInput {
    pub fn new(
        id: &str,
        placeholder: &str,
        icon_button: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = input_state(placeholder, window, cx);
        let sub = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.add(window, cx);
            }
        });
        Self {
            id: SharedString::from(id.to_string()),
            items: Vec::new(),
            input,
            icon_button,
            _sub: sub,
        }
    }

    pub fn items(&self) -> &[String] {
        &self.items
    }

    pub fn set_items(&mut self, items: Vec<String>, cx: &mut Context<Self>) {
        self.items = items;
        cx.notify();
    }

    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = input_value(&self.input, cx);
        if value.is_empty() {
            return;
        }
        self.items.push(value);
        self.input.update(cx, |s, cx| s.set_value("", window, cx));
        cx.emit(ListEvent::Changed);
        cx.notify();
    }
}

impl Render for ListInput {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let id = self.id.clone();
        let badges = self.items.iter().enumerate().map(|(i, item)| {
            badge(BadgeVariant::Secondary, item.clone()).child(
                div()
                    .id((SharedString::from(format!("{id}-remove")), i))
                    .cursor_pointer()
                    .hover(|s| s.text_color(color::destructive()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if i < this.items.len() {
                            this.items.remove(i);
                            cx.emit(ListEvent::Changed);
                            cx.notify();
                        }
                    }))
                    .child(icon(Lucide::X).size_3()),
            )
        });
        let button = if self.icon_button {
            Button::new(SharedString::from(format!("{}-add", self.id)))
                .variant(Variant::Outline)
                .size(Size::Icon)
                .child(icon(Lucide::Plus))
        } else {
            Button::new(SharedString::from(format!("{}-add", self.id)))
                .variant(Variant::Secondary)
                .child("Add")
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .when(!self.items.is_empty(), |el| el.child(div().flex().flex_wrap().gap_2().children(badges)))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().flex_1().child(text_input(&self.input)))
                    .child(button.on_click(cx.listener(|this, _, window, cx| this.add(window, cx)))),
            )
    }
}

// --- Combobox (`Popover` + `Command`) ---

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
        let search = input_state(search_placeholder, window, cx);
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

// --- Dropzone (`components/ui/dropzone.tsx`) ---

/// Recadro `border-2 border-dashed bg-muted/20` que abre o selector de ficheiros ao premer
/// e acepta ficheiros arrastrados. `on_file` recibe a primeira ruta.
pub fn dropzone(
    id: impl Into<ElementId>,
    drop_message: &'static str,
    height: Pixels,
    on_file: impl Fn(std::path::PathBuf, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let on_file = std::rc::Rc::new(on_file);
    let on_drop = on_file.clone();
    div()
        .id(id.into())
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .h(height)
        .px_2()
        .py_4()
        .rounded(radius::xl())
        .border_2()
        .border_dashed()
        .border_color(color::border())
        .bg(color::alpha(color::muted(), 0.2))
        .text_color(color::muted_foreground())
        .cursor_pointer()
        .hover(|s| s.border_color(color::alpha(color::muted_foreground(), 0.5)))
        .drag_over::<ExternalPaths>(|s, _, _, _| s.border_color(color::alpha(color::muted_foreground(), 0.5)))
        .on_drop(move |paths: &ExternalPaths, window, cx| {
            if let Some(path) = paths.paths().first() {
                on_drop(path.clone(), window, cx);
            }
        })
        .on_click(move |_, window, cx| {
            let receiver = cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: None,
            });
            let on_file = on_file.clone();
            window
                .spawn(cx, async move |cx| {
                    if let Ok(Ok(Some(paths))) = receiver.await
                        && let Some(path) = paths.into_iter().next()
                    {
                        cx.update(|window, cx| on_file(path, window, cx)).ok();
                    }
                })
                .detach();
        })
        .child(icon(Lucide::Folder).size_6())
        .child(div().text_xl().font_weight(FontWeight::MEDIUM).text_center().child(drop_message))
}
