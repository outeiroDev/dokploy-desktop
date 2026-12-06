//! ≈ `components/ui/select.tsx` dentro dun `FormItem` (`SelectTrigger` a todo o ancho): o que usan os formularios
//! de `project/` (crear servizos, duplicar, importar) e as tarxetas de `application/advanced`.
//! O menú pinta por riba dos diálogos e mide polo menos o ancho do disparador.

use std::time::{Duration, Instant};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};

/// `gpui_base::POPUP_PRIORITY`: por riba das capas dos diálogos.
const POPUP_PRIORITY: usize = 100;

pub enum FormSelectEvent {
    Change,
}

/// Opción do `Select`: valor, texto e un texto secundario á dereita (`Default`, IP...).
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

/// `Select` de shadcn ocupando todo o ancho do formulario (`SelectTrigger` = `w-full h-10`).
/// O valor baleiro é "sen elixir" (amósase o placeholder).
pub struct FormSelect {
    options: Vec<SelectOption>,
    value: SharedString,
    placeholder: SharedString,
    /// `SelectLabel` ao final do grupo (`Servers (n)`).
    footer: Option<SharedString>,
    open: bool,
    closed_at: Option<Instant>,
    /// Ancho do disparador no último frame (`min-w-(--radix-select-trigger-width)`).
    trigger_width: std::rc::Rc<std::cell::Cell<Pixels>>,
}

impl EventEmitter<FormSelectEvent> for FormSelect {}

impl FormSelect {
    pub fn new(placeholder: impl Into<SharedString>) -> Self {
        Self {
            options: Vec::new(),
            value: SharedString::default(),
            placeholder: placeholder.into(),
            footer: None,
            open: false,
            closed_at: None,
            trigger_width: std::rc::Rc::new(std::cell::Cell::new(px(240.))),
        }
    }

    /// Crea o select como entidade, sen valor.
    pub fn build(placeholder: &'static str, options: Vec<SelectOption>, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self::new(placeholder).with_options(options, ""))
    }

    pub fn with_options(mut self, options: Vec<SelectOption>, value: impl Into<SharedString>) -> Self {
        self.options = options;
        self.value = value.into();
        self
    }

    pub fn set_options(&mut self, options: Vec<SelectOption>, cx: &mut Context<Self>) {
        self.options = options;
        cx.notify();
    }

    pub fn set_footer(&mut self, footer: Option<SharedString>, cx: &mut Context<Self>) {
        self.footer = footer;
        cx.notify();
    }

    pub fn set_placeholder(&mut self, placeholder: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.placeholder = placeholder.into();
        cx.notify();
    }

    /// Valor elixido (baleiro se non hai).
    pub fn value(&self) -> &str {
        &self.value
    }

    /// Valor elixido, `None` se non hai.
    pub fn selected(&self) -> Option<&str> {
        (!self.value.is_empty()).then_some(self.value.as_ref())
    }

    /// Cambia o valor sen emitir `Change` (reset do formulario). Baleiro volve ao placeholder.
    pub fn set_value(&mut self, value: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.value = value.into();
        cx.notify();
    }

    fn select(&mut self, value: SharedString, cx: &mut Context<Self>) {
        self.open = false;
        if value != self.value {
            self.value = value;
            cx.emit(FormSelectEvent::Change);
        }
        cx.notify();
    }
}

impl Render for FormSelect {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.options.iter().find(|o| o.value == self.value).cloned();
        let is_placeholder = selected.is_none();

        let trigger = div()
            .id("form-select-trigger")
            .flex()
            .items_center()
            .justify_between()
            .gap_1p5()
            .w_full()
            .h_10()
            .py_2()
            .pr_2()
            .pl_2p5()
            .rounded(radius::lg())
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
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .when(is_placeholder, |el| {
                        el.text_color(color::muted_foreground()).child(self.placeholder.clone())
                    })
                    .when_some(selected, |el, o| {
                        el.child(div().truncate().child(o.label)).when_some(o.hint, |el, h| {
                            el.child(div().text_xs().text_color(color::muted_foreground()).child(h))
                        })
                    }),
            )
            .child(icon(Lucide::ChevronDown).text_color(color::muted_foreground()));

        let menu = self.open.then(|| {
            let items = self.options.iter().enumerate().map(|(i, o)| {
                let is_selected = o.value == self.value;
                let value = o.value.clone();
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
                    .child(o.label.clone())
                    .when_some(o.hint.clone(), |el, h| {
                        el.child(div().text_xs().text_color(color::muted_foreground()).child(h))
                    })
                    .when(is_selected, |el| el.child(div().absolute().right_2().child(icon(Lucide::Check))))
            });
            let content = div()
                .id("form-select-content")
                .flex()
                .flex_col()
                .min_w(self.trigger_width.get())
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
                .when_some(self.footer.clone(), |el, f| {
                    // `SelectLabel`: `px-2 py-1.5 text-xs text-muted-foreground`
                    el.child(div().px_2().py_1p5().text_xs().text_color(color::muted_foreground()).child(f))
                });
            // Coma `dropdown_menu::popover_below`, pero por riba dos diálogos (que usan
            // `deferred` con prioridade 10+): a mesma prioridade que os popups de gpui-kit.
            div().absolute().top_full().left_0().size_0().child(
                deferred(
                    anchored()
                        .anchor(Anchor::TopLeft)
                        .snap_to_window_with_margin(px(8.))
                        .child(div().mt_1().child(content)),
                )
                .with_priority(POPUP_PRIORITY),
            )
        });

        let width = self.trigger_width.clone();
        div()
            .relative()
            .w_full()
            .child(trigger)
            .child(
                canvas(move |bounds, _, _| width.set(bounds.size.width), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .children(menu)
    }
}
