//! Pezas de formulario que usan as tarxetas de `advanced/` e `patches/`
//! (`components/ui/form.tsx`, `label.tsx`, `select.tsx` a ancho completo, `tooltip.tsx`...).
//!
//! Primitivas propias desta feature: `components/ui` non ten `Form*` nin un select `w-full`.

use std::future::Future;
use std::time::{Duration, Instant};

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::Value;

use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::card;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};

/// Mensaxe do erro dunha chamada: o `message` de tRPC se o hai (`error.message` en Dokploy).
pub fn error_message(err: &anyhow::Error) -> String {
    if let Some(dokploy_api::Error::Api { body, .. }) = err.downcast_ref::<dokploy_api::Error>()
        && let Some(message) = serde_json::from_str::<Value>(body)
            .ok()
            .and_then(|v| v.get("message").and_then(Value::as_str).map(str::to_string))
    {
        return message;
    }
    format!("{err:#}")
}

/// Toast de erro dunha mutation: texto fixo ou, con `None`, a mensaxe da API.
#[derive(Clone, Copy)]
pub enum OnError {
    Toast(&'static str),
    Message,
}

/// Executa unha mutation: toast de éxito/erro e `done(this, ok)` ao acabar
/// (limpar o `isPending`, recargar datos, pechar o diálogo...).
pub fn mutate<T: 'static>(
    request: impl Future<Output = anyhow::Result<()>> + 'static,
    success: impl Into<SharedString>,
    on_error: OnError,
    window: &mut Window,
    cx: &mut Context<T>,
    done: impl FnOnce(&mut T, bool, &mut Window, &mut Context<T>) + 'static,
) {
    let success = success.into();
    cx.spawn_in(window, async move |this, cx| {
        let result = request.await;
        this.update_in(cx, |this, window, cx| {
            let ok = result.is_ok();
            match result {
                Ok(()) => {
                    sonner::success(success, None, cx);
                }
                Err(err) => {
                    match on_error {
                        OnError::Toast(text) => sonner::error(text, cx),
                        OnError::Message => sonner::error(error_message(&err), cx),
                    };
                }
            }
            done(this, ok, window, cx);
            cx.notify();
        })
        .ok();
    })
    .detach();
}

/// `<Card className="bg-background">`
pub fn card() -> Div {
    card::card().bg(color::background()).w_full()
}

/// `CardHeader` con `CardTitle className="text-xl"` + `CardDescription`.
pub fn header_text(title: impl IntoElement, description: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1p5()
        .min_w_0()
        .child(div().text_xl().font_weight(FontWeight::MEDIUM).child(title))
        .child(card::description(description))
}

/// `FormLabel` / `Label`: `text-sm font-medium`.
pub fn label(text: impl Into<SharedString>) -> Div {
    div().text_sm().font_weight(FontWeight::MEDIUM).child(text.into())
}

/// `FormDescription`: `text-sm text-muted-foreground`.
pub fn description(text: impl Into<SharedString>) -> Div {
    div().text_sm().text_color(color::muted_foreground()).child(text.into())
}

/// `FormMessage`: `text-sm text-destructive`.
pub fn message(text: impl Into<SharedString>) -> Div {
    div().text_sm().text_color(color::destructive()).child(text.into())
}

/// `FormItem` (`grid gap-2`): etiqueta, control, descrición e erro.
pub fn item(
    label_el: Option<AnyElement>,
    control: impl IntoElement,
    desc: Option<&'static str>,
    error: Option<SharedString>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .w_full()
        .children(label_el)
        .child(control)
        .when_some(desc, |el, d| el.child(description(d)))
        .when_some(error, |el, e| el.child(message(e)))
}

/// `FormItem` co patrón dos formularios de swarm: etiqueta, descrición e despois o control.
pub fn item_described(
    label_text: &'static str,
    desc: &'static str,
    control: impl IntoElement,
    error: Option<SharedString>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .w_full()
        .child(label(label_text))
        .child(description(desc))
        .child(control)
        .when_some(error, |el, e| el.child(message(e)))
}

/// Estado dun `<Input placeholder>`.
pub fn input_state(placeholder: impl Into<SharedString>, window: &mut Window, cx: &mut App) -> Entity<InputState> {
    let placeholder = placeholder.into();
    cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
}

/// `<Input>` a ancho completo: `h-10 rounded-lg border-input bg-input/30 px-3 text-sm`.
pub fn input(state: &Entity<InputState>) -> Input {
    Input::new(state)
        .h_10()
        .w_full()
        .rounded(radius::lg())
        .border_color(color::input())
        .bg(color::alpha(color::input(), 0.3))
        .text_sm()
}

/// Valor dun input (`field.value`).
pub fn value(state: &Entity<InputState>, cx: &App) -> String {
    state.read(cx).value().to_string()
}

/// Pon o valor dun input (`form.reset`).
pub fn set(state: &Entity<InputState>, value: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    let value = value.into();
    state.update(cx, |s, cx| s.set_value(value, window, cx));
}

/// Texto dun campo numérico do JSON (`healthCheckSwarm.Interval`...), baleiro se non hai.
pub fn json_number_text(value: Option<&Value>) -> String {
    match value {
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    }
}

/// `z.coerce.number().optional()`: baleiro → `None`; texto non numérico → erro.
pub fn parse_number(text: &str) -> Result<Option<Value>, SharedString> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if let Ok(n) = text.parse::<i64>() {
        return Ok(Some(n.into()));
    }
    text.parse::<f64>()
        .ok()
        .and_then(serde_json::Number::from_f64)
        .map(|n| Some(Value::Number(n)))
        .ok_or_else(|| "Expected number, received nan".into())
}

/// `<Info className="size-4 text-muted-foreground" />` cun `Tooltip`.
pub fn info_tooltip(id: impl Into<ElementId>, text: &'static str) -> Stateful<Div> {
    div()
        .id(id.into())
        .cursor_default()
        .child(icon(Lucide::Info).text_color(color::muted_foreground()))
        .tooltip(move |window, cx| Tooltip::new(text).build(window, cx))
}

/// Cabeceira dun `Dialog`: `DialogTitle` + `DialogDescription`.
pub fn dialog_title(title: impl Into<SharedString>, desc: Option<SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(title.into()))
        .when_some(desc, |el, d| {
            el.child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::NORMAL)
                    .text_color(color::muted_foreground())
                    .child(d),
            )
        })
}

/// Estado baleiro das listas (`Rss`, `Split`, `LockKeyhole`, `Package` + texto + botón).
pub fn empty_state(glyph: Lucide, text: &'static str, action: Option<AnyElement>) -> Div {
    div()
        .flex()
        .flex_col()
        .w_full()
        .items_center()
        .justify_center()
        .gap_3()
        .pt_10()
        .child(icon(glyph).size_8().text_color(color::muted_foreground()))
        .child(div().text_base().text_color(color::muted_foreground()).child(text))
        .children(action)
}

/// Unha columna `flex flex-col gap-1` co título `font-medium` e o valor `text-sm text-muted-foreground`.
pub fn detail(title: &'static str, value: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .min_w(px(120.))
        .child(div().font_weight(FontWeight::MEDIUM).child(title))
        .child(div().text_sm().text_color(color::muted_foreground()).child(value.into()))
}

/// Fila dunha lista de elementos (`flex justify-between gap-10 border rounded-lg p-4`).
pub fn list_row(details: impl IntoIterator<Item = Div>, actions: impl IntoElement) -> Div {
    div()
        .flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap_10()
        .p_4()
        .rounded(radius::lg())
        .border_1()
        .border_color(color::border())
        .child(div().flex().flex_wrap().gap_8().children(details))
        .child(div().flex().flex_row().gap_4().child(actions))
}

/// Botón de editar dunha fila: `ghost size=icon` con `PenBoxIcon size-3.5 text-primary group-hover:text-blue-500`.
pub fn edit_button(id: impl Into<ElementId>) -> Button {
    Button::new(id)
        .variant(Variant::Ghost)
        .size(Size::Icon)
        .child(icon(Lucide::SquarePen).size_3p5().text_color(color::primary()))
}

/// Botón de borrar dunha fila: `ghost size=icon` con `Trash2 size-4 text-primary group-hover:text-red-500`.
pub fn delete_button(id: impl Into<ElementId>) -> Button {
    Button::new(id)
        .variant(Variant::Ghost)
        .size(Size::Icon)
        .child(crate::components::ui::icon::trash_2().text_color(color::primary()))
}

/// `Loader2 animate-spin`
pub fn spinner(size: Pixels) -> impl IntoElement {
    icon(Lucide::LoaderCircle).size(size).with_animation(
        "advanced-spinner",
        Animation::new(Duration::from_secs(1)).repeat(),
        |icon, delta| icon.rotate(percentage(delta)),
    )
}

/// Evento de [`FormSelect`].
pub enum FormSelectEvent {
    Change,
}

/// Opción dun [`FormSelect`]: valor, etiqueta e texto secundario opcional (`text-xs text-muted-foreground`).
#[derive(Clone)]
pub struct SelectOption {
    pub value: SharedString,
    pub label: SharedString,
    pub hint: Option<SharedString>,
}

impl SelectOption {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            hint: None,
        }
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

/// `<Select>` de formulario (`SelectTrigger` `w-full`), con `SelectLabel` opcional ao final.
pub struct FormSelect {
    options: Vec<SelectOption>,
    value: Option<SharedString>,
    placeholder: SharedString,
    group_label: Option<SharedString>,
    open: bool,
    closed_at: Option<Instant>,
}

impl EventEmitter<FormSelectEvent> for FormSelect {}

impl FormSelect {
    pub fn new(placeholder: impl Into<SharedString>, options: Vec<SelectOption>) -> Self {
        Self {
            options,
            value: None,
            placeholder: placeholder.into(),
            group_label: None,
            open: false,
            closed_at: None,
        }
    }

    /// Crea o select como entidade.
    pub fn build(placeholder: &'static str, options: Vec<SelectOption>, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self::new(placeholder, options))
    }

    pub fn value(&self) -> Option<&str> {
        self.value.as_ref().map(|v| v.as_ref())
    }

    /// `form.setValue` (sen emitir `Change`). `None` volve ao placeholder.
    pub fn set_value(&mut self, value: Option<&str>, cx: &mut Context<Self>) {
        self.value = value.map(|v| SharedString::from(v.to_string()));
        cx.notify();
    }

    pub fn set_options(&mut self, options: Vec<SelectOption>, cx: &mut Context<Self>) {
        self.options = options;
        cx.notify();
    }

    pub fn set_group_label(&mut self, label: Option<SharedString>, cx: &mut Context<Self>) {
        self.group_label = label;
        cx.notify();
    }

    fn select(&mut self, value: SharedString, cx: &mut Context<Self>) {
        self.open = false;
        if self.value.as_ref() != Some(&value) {
            self.value = Some(value);
            cx.emit(FormSelectEvent::Change);
        }
        cx.notify();
    }
}

impl Render for FormSelect {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self
            .options
            .iter()
            .find(|o| Some(&o.value) == self.value.as_ref())
            .map(|o| o.label.clone());
        let is_placeholder = selected.is_none();

        let trigger = div()
            .id("form-select-trigger")
            .flex()
            .items_center()
            .justify_between()
            .gap_1p5()
            .w_full()
            .h_10()
            .rounded(radius::lg())
            .py_2()
            .pr_2()
            .pl_2p5()
            .border_1()
            .border_color(color::input())
            .bg(color::alpha(color::input(), 0.3))
            .text_sm()
            .whitespace_nowrap()
            .cursor_pointer()
            .hover(|s| s.bg(color::alpha(color::input(), 0.5)))
            .on_click(cx.listener(|this, _, _, cx| {
                let just_closed = this.closed_at.is_some_and(|t| t.elapsed() < Duration::from_millis(200));
                this.open = !this.open && !just_closed;
                cx.notify();
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(is_placeholder, |el| el.text_color(color::muted_foreground()))
                    .child(selected.unwrap_or_else(|| self.placeholder.clone())),
            )
            .child(icon(Lucide::ChevronDown).text_color(color::muted_foreground()));

        let menu = self.open.then(|| {
            let items = self.options.iter().enumerate().map(|(i, option)| {
                let is_selected = Some(&option.value) == self.value.as_ref();
                let value = option.value.clone();
                div()
                    .id(("form-select-item", i))
                    .relative()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .py_1p5()
                    .pr_8()
                    .pl_2()
                    .rounded(radius::md())
                    .text_sm()
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .hover(|s| s.bg(color::secondary()))
                    .on_click(cx.listener(move |this, _, _, cx| this.select(value.clone(), cx)))
                    .child(option.label.clone())
                    .when_some(option.hint.clone(), |el, hint| {
                        el.child(div().text_xs().text_color(color::muted_foreground()).child(hint))
                    })
                    .when(is_selected, |el| el.child(div().absolute().right_2().child(icon(Lucide::Check))))
            });
            let content = div()
                .id("form-select-content")
                .flex()
                .flex_col()
                .min_w(px(240.))
                .max_h(px(384.))
                .overflow_y_scroll()
                .p_1()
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
                .children(items)
                .when_some(self.group_label.clone(), |el, label| {
                    // `SelectLabel`: `px-2 py-1.5 text-xs text-muted-foreground`
                    el.child(div().px_2().py_1p5().text_xs().text_color(color::muted_foreground()).child(label))
                });
            crate::components::ui::dropdown_menu::popover_below(false, content)
        });

        div().relative().w_full().child(trigger).children(menu)
    }
}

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
        let state = input_state(self.placeholder(self.rows.len()), window, cx);
        set(&state, value.to_string(), window, cx);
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
        self.rows.iter().map(|s| value(s, cx)).collect()
    }
}

/// Liña de botóns do pé dun formulario: `flex justify-end gap-2`.
pub fn footer() -> Div {
    div().flex().justify_end().gap_2().w_full()
}

/// Texto con partes en negra (`<strong>`) dentro dun parágrafo: `(texto, negra)`.
pub fn rich(parts: &[(&str, bool)]) -> StyledText {
    let mut text = String::new();
    let mut highlights = Vec::new();
    for (part, bold) in parts {
        let start = text.len();
        text.push_str(part);
        if *bold {
            highlights.push((
                start..text.len(),
                HighlightStyle {
                    font_weight: Some(FontWeight::BOLD),
                    ..Default::default()
                },
            ));
        }
    }
    StyledText::new(text).with_highlights(highlights)
}
