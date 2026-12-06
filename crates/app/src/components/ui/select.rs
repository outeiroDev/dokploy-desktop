//! ≈ `components/ui/select.tsx` (Radix Select con `position="popper"`).
//!
//! - `Select`: entidade con estado propio (opcións, valor, aberto). Emite
//!   `SelectEvent::Change` cando cambia o valor; a vista pai subscríbese con `cx.subscribe`.
//! - `select(...)`: o mesmo trigger (`h-10 rounded-lg border-input bg-input/30`) sen estado,
//!   cun menú despregable de `gpui-kit` (o valor vive na vista pai).

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::component::button::Button as KitButton;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};

pub enum SelectEvent {
    /// O valor cambiou (léase con `Select::value`).
    Change,
}

pub struct Select {
    options: Vec<(SharedString, SharedString)>,
    value: SharedString,
    placeholder: SharedString,
    width: Pixels,
    small: bool,
    open: bool,
    /// O clic fóra pecha antes de que chegue o clic do disparador: sen isto volvería abrir.
    closed_at: Option<Instant>,
}

impl EventEmitter<SelectEvent> for Select {}

impl Select {
    /// `width`: o `w-[...]` do `SelectTrigger` en Dokploy.
    pub fn new(value: impl Into<SharedString>, width: f32) -> Self {
        Self {
            options: Vec::new(),
            value: value.into(),
            placeholder: SharedString::default(),
            width: px(width),
            small: false,
            open: false,
            closed_at: None,
        }
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// `h-8` (os selectores de paxinación).
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }

    /// Opcións `(valor, etiqueta)`.
    pub fn options<V, L>(mut self, options: impl IntoIterator<Item = (V, L)>) -> Self
    where
        V: Into<SharedString>,
        L: Into<SharedString>,
    {
        self.options = options.into_iter().map(|(v, l)| (v.into(), l.into())).collect();
        self
    }

    pub fn set_options<V, L>(&mut self, options: impl IntoIterator<Item = (V, L)>, cx: &mut Context<Self>)
    where
        V: Into<SharedString>,
        L: Into<SharedString>,
    {
        self.options = options.into_iter().map(|(v, l)| (v.into(), l.into())).collect();
        cx.notify();
    }

    pub fn value(&self) -> &SharedString {
        &self.value
    }

    /// Cambia o valor dende fóra (p.ex. ao cargar o formulario), sen emitir `Change`.
    pub fn set_value(&mut self, value: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.value = value.into();
        cx.notify();
    }

    fn select(&mut self, value: SharedString, cx: &mut Context<Self>) {
        self.open = false;
        if value != self.value {
            self.value = value;
            cx.emit(SelectEvent::Change);
        }
        cx.notify();
    }
}

impl Render for Select {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = self
            .options
            .iter()
            .find(|(v, _)| *v == self.value)
            .map(|(_, l)| l.clone());
        let is_placeholder = label.is_none();

        // `SelectTrigger`: `flex items-center justify-between gap-1.5 rounded-lg border border-input
        // py-2 pr-2 pl-2.5 text-sm h-10 dark:bg-input/30 dark:hover:bg-input/50`
        let trigger = div()
            .id("select-trigger")
            .flex()
            .items_center()
            .justify_between()
            .gap_1p5()
            .w(self.width)
            .when(self.small, |el| el.h_8().rounded(radius::md()))
            .when(!self.small, |el| el.h_10().rounded(radius::lg()))
            .py_2()
            .pr_2()
            .pl_2p5()
            .border_1()
            .border_color(color::input())
            .bg(color::alpha(color::input(), 0.3))
            .hover(|s| s.bg(color::alpha(color::input(), 0.5)))
            .text_sm()
            .whitespace_nowrap()
            .cursor_pointer()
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
                    .child(label.unwrap_or_else(|| self.placeholder.clone())),
            )
            .child(icon(Lucide::ChevronDown).text_color(color::muted_foreground()));

        let menu = self.open.then(|| {
            let items = self.options.iter().enumerate().map(|(i, (value, label))| {
                let selected = *value == self.value;
                let value = value.clone();
                // `SelectItem`: `relative flex items-center gap-1.5 rounded-md py-1.5 pr-8 pl-2 text-sm focus:bg-accent`
                div()
                    .id(("select-item", i))
                    .relative()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .py_1p5()
                    .pr_8()
                    .pl_2()
                    .rounded(radius::md())
                    .text_sm()
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .hover(|s| s.bg(color::secondary()))
                    .on_click(cx.listener(move |this, _, _, cx| this.select(value.clone(), cx)))
                    .child(label.clone())
                    .when(selected, |el| {
                        el.child(div().absolute().right_2().child(icon(Lucide::Check)))
                    })
            });
            // `SelectContent`: `min-w-36 rounded-lg bg-popover shadow-md ring-1 ring-foreground/10 p-1`
            let content = div()
                .id("select-content")
                .flex()
                .flex_col()
                .min_w(self.width.max(px(144.)))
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
                .children(items);
            crate::components::ui::dropdown_menu::popover_below(false, content)
        });

        div().relative().flex_shrink_0().child(trigger).children(menu)
    }
}

// --- Select sen estado (menú despregable) ---

/// Opción de `select`.
pub struct SelectOption {
    pub value: SharedString,
    pub label: SharedString,
}

impl SelectOption {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}

/// `<Select value onValueChange>` + `<SelectTrigger className="w-[...]">`.
pub fn select(
    id: impl Into<ElementId>,
    width: Pixels,
    options: Vec<SelectOption>,
    selected: &str,
    on_change: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label = options
        .iter()
        .find(|o| o.value.as_ref() == selected)
        .map(|o| o.label.clone())
        .unwrap_or_default();
    let selected: SharedString = selected.to_string().into();
    let on_change = Rc::new(on_change);
    let options = Rc::new(options);
    KitButton::new(id)
        .outline()
        .dropdown_caret(true)
        .label(label)
        .w(width)
        .h_10()
        .rounded(radius::lg())
        .border_color(color::input())
        .bg(color::alpha(color::input(), 0.3))
        .dropdown_menu(move |mut menu, _, _| {
            for option in options.iter() {
                let value = option.value.clone();
                let on_change = on_change.clone();
                menu = menu.item(
                    PopupMenuItem::new(option.label.clone())
                        .checked(option.value == selected)
                        .on_click(move |_, window, cx| on_change(&value, window, cx)),
                );
            }
            menu
        })
}

/// `<Select disabled>` de só lectura (o "Sqld Node" de libsql).
pub fn disabled_select(value: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_1p5()
        .h_10()
        .w_full()
        .py_2()
        .pr_2()
        .pl_2p5()
        .rounded(radius::lg())
        .border_1()
        .border_color(color::input())
        .bg(color::alpha(color::input(), 0.3))
        .opacity(0.5)
        .text_sm()
        .child(value.into())
        .child(icon(Lucide::ChevronDown).text_color(color::muted_foreground()))
}
