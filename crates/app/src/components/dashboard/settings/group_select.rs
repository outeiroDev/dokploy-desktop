//! `Select` de ancho completo con grupos (`SelectGroup` + `SelectLabel`): o selector de
//! servidor de `handle-registry.tsx` ("Deploy Servers" / "Build Servers" / "None"), o de
//! `handle-destinations.tsx` ("Servers" / "None") e o de provedor S3.
//!
//! Primitiva propia de settings: os `FormSelect` doutras features non teñen grupos.
//! O pai observa a entidade (`cx.observe`) para repintar ao cambiar o valor.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};

/// `gpui_base::POPUP_PRIORITY`: por riba das capas dos diálogos.
const POPUP_PRIORITY: usize = 100;

/// Un `SelectGroup`: `SelectLabel` opcional e as opcións `(valor, texto)`.
pub struct Group {
    pub label: Option<SharedString>,
    pub items: Vec<(SharedString, SharedString)>,
}

impl Group {
    pub fn new(label: Option<&'static str>, items: impl IntoIterator<Item = (String, String)>) -> Self {
        Self {
            label: label.map(SharedString::from),
            items: items.into_iter().map(|(v, l)| (v.into(), l.into())).collect(),
        }
    }
}

pub struct GroupSelect {
    groups: Vec<Group>,
    value: SharedString,
    placeholder: SharedString,
    open: bool,
    closed_at: Option<Instant>,
    /// `min-w-(--radix-select-trigger-width)`.
    trigger_width: Rc<Cell<Pixels>>,
}

impl GroupSelect {
    pub fn new(placeholder: &'static str) -> Self {
        Self {
            groups: Vec::new(),
            value: SharedString::default(),
            placeholder: placeholder.into(),
            open: false,
            closed_at: None,
            trigger_width: Rc::new(Cell::new(px(240.))),
        }
    }

    pub fn set_groups(&mut self, groups: Vec<Group>, cx: &mut Context<Self>) {
        self.groups = groups;
        cx.notify();
    }

    /// `field.value` (baleiro = sen escoller).
    pub fn value(&self) -> &str {
        &self.value
    }

    /// Valor para a API: `None` se non se escolleu nada.
    pub fn selected(&self) -> Option<String> {
        (!self.value.is_empty()).then(|| self.value.to_string())
    }

    /// `form.reset` / `form.setValue`.
    pub fn set_value(&mut self, value: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.value = value.into();
        cx.notify();
    }

    fn select(&mut self, value: SharedString, cx: &mut Context<Self>) {
        self.open = false;
        self.value = value;
        cx.notify();
    }
}

impl Render for GroupSelect {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = self
            .groups
            .iter()
            .flat_map(|g| g.items.iter())
            .find(|(v, _)| *v == self.value)
            .map(|(_, l)| l.clone());
        let is_placeholder = label.is_none();

        let trigger = div()
            .id("group-select-trigger")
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
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(is_placeholder, |el| el.text_color(color::muted_foreground()))
                    .child(label.unwrap_or_else(|| self.placeholder.clone())),
            )
            .child(icon(Lucide::ChevronDown).text_color(color::muted_foreground()));

        let menu = self.open.then(|| {
            let mut ix = 0usize;
            let mut rows: Vec<AnyElement> = Vec::new();
            for group in &self.groups {
                if let Some(label) = group.label.clone() {
                    // `SelectLabel`: `px-2 py-1.5 text-xs text-muted-foreground`
                    rows.push(
                        div()
                            .px_2()
                            .py_1p5()
                            .text_xs()
                            .text_color(color::muted_foreground())
                            .child(label)
                            .into_any_element(),
                    );
                }
                for (value, text) in &group.items {
                    let selected = *value == self.value;
                    let value = value.clone();
                    rows.push(
                        div()
                            .id(("group-select-item", ix))
                            .relative()
                            .flex()
                            .items_center()
                            .py_1p5()
                            .pr_8()
                            .pl_2()
                            .rounded(radius::md())
                            .text_sm()
                            .whitespace_nowrap()
                            .cursor_pointer()
                            .hover(|s| s.bg(color::secondary()))
                            .on_click(cx.listener(move |this, _, _, cx| this.select(value.clone(), cx)))
                            .child(text.clone())
                            .when(selected, |el| el.child(div().absolute().right_2().child(icon(Lucide::Check))))
                            .into_any_element(),
                    );
                    ix += 1;
                }
            }
            let content = div()
                .id("group-select-content")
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
                .children(rows);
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
