//! ≈ `components/ui/dropdown-menu.tsx`: panel, etiqueta e elementos.
//!
//! - `dropdown(...)`: o `DropdownMenu` completo sobre o `Popover` de gpui-kit. Os elementos
//!   (`Entry`) poden levar cor (`text-destructive`) e desactivarse; ao premer un, o menú
//!   péchase e execútase a acción.
//! - `content`/`label`/`item` + `popover_below`: as pezas soltas para menús cuxo estado
//!   (aberto/pechado) vive na vista que os usa; `popover_below` pinta o panel por riba do
//!   resto (`deferred` + `anchored`) colgado do borde inferior do disparador.

use std::rc::Rc;

use gpui_kit::base::Selectable;
use gpui_kit::component::popover::Popover;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::globals::{color, radius};

/// `DropdownMenuContent`: `min-w-32 rounded-lg bg-popover p-1 shadow-md ring-1 ring-foreground/10`.
pub fn content() -> Div {
    div()
        .flex()
        .flex_col()
        .min_w_32()
        .p_1()
        .rounded(radius::lg())
        .bg(color::card())
        .text_color(color::foreground())
        .shadow_md()
        .border_1()
        .border_color(color::alpha(color::foreground(), 0.1))
}

/// `DropdownMenuLabel`: `px-1.5 py-1 text-xs font-medium text-muted-foreground`.
pub fn label(text: impl Into<SharedString>) -> Div {
    div()
        .px_1p5()
        .py_1()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(color::muted_foreground())
        .truncate()
        .child(text.into())
}

/// `DropdownMenuItem`: `flex items-center gap-1.5 rounded-md px-1.5 py-1 text-sm focus:bg-accent`.
pub fn item(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .gap_1p5()
        .px_1p5()
        .py_1()
        .rounded(radius::md())
        .text_sm()
        .cursor_pointer()
        .hover(|s| s.bg(color::secondary()))
}

/// Coloca `content` debaixo do disparador. Debe ser fillo dun contedor `relative`.
/// `align_end`: o borde dereito do panel aliñado co do disparador (`align="end"`).
pub fn popover_below(align_end: bool, content: impl IntoElement) -> impl IntoElement {
    let corner = div().absolute().top_full().size_0();
    let corner = if align_end { corner.right_0() } else { corner.left_0() };
    corner.child(
        deferred(
            anchored()
                .anchor(if align_end { Anchor::TopRight } else { Anchor::TopLeft })
                .snap_to_window_with_margin(px(8.))
                .child(div().mt_1().child(content)),
        )
        .with_priority(1),
    )
}

// --- `DropdownMenu` completo ---

pub type Action = Rc<dyn Fn(&mut Window, &mut App)>;

pub enum Entry {
    /// `DropdownMenuLabel`
    Label(SharedString),
    /// `DropdownMenuSeparator`
    Separator,
    Item {
        icon: Option<AnyElement>,
        label: SharedString,
        color: Option<Hsla>,
        disabled: bool,
        on_click: Action,
    },
    /// Contido libre (p.ex. a lista de ambientes con botóns).
    Element(AnyElement),
}

impl Entry {
    pub fn item(
        icon: Option<impl IntoElement>,
        label: impl Into<SharedString>,
        on_click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self::Item {
            icon: icon.map(IntoElement::into_any_element),
            label: label.into(),
            color: None,
            disabled: false,
            on_click: Rc::new(on_click),
        }
    }

    pub fn color(self, c: Hsla) -> Self {
        match self {
            Self::Item {
                icon,
                label,
                disabled,
                on_click,
                ..
            } => Self::Item {
                icon,
                label,
                color: Some(c),
                disabled,
                on_click,
            },
            other => other,
        }
    }
}

/// Menú despregable. `entries` chámase en cada render do panel e recibe a acción que o
/// pecha (para os `Entry::Element` con botóns propios).
pub fn dropdown<T>(
    id: impl Into<ElementId>,
    trigger: T,
    align_end: bool,
    width: Option<Pixels>,
    entries: impl Fn(Action, &mut Window, &mut App) -> Vec<Entry> + 'static,
) -> Popover
where
    T: Selectable + IntoElement + 'static,
{
    let entries = Rc::new(entries);
    // `DropdownMenuContent`: `min-w-32 rounded-lg bg-popover p-1 shadow-md ring-1`
    Popover::new(id)
        .anchor(if align_end { Anchor::TopRight } else { Anchor::TopLeft })
        .trigger(trigger)
        .p_1()
        .min_w_32()
        .rounded(crate::globals::radius::lg())
        .when_some(width, |el, w| el.w(w))
        .content(move |_, window, cx| {
            let state = cx.entity();
            let dismiss: Action = {
                let state = state.clone();
                Rc::new(move |window, cx| state.update(cx, |s, cx| s.dismiss(window, cx)))
            };
            let list = entries(dismiss, window, cx);
            let children = list.into_iter().enumerate().map(|(i, entry)| match entry {
                Entry::Label(text) => label(text).into_any_element(),
                Entry::Separator => div().h_px().mx(px(-4.)).my_1().bg(color::border()).into_any_element(),
                Entry::Element(el) => el,
                Entry::Item {
                    icon,
                    label,
                    color: text_color,
                    disabled,
                    on_click,
                } => {
                    let state = state.clone();
                    item(("menu-item", i))
                        .gap_2()
                        .px_2()
                        .py_1p5()
                        .when_some(text_color, |el, c| el.text_color(c))
                        .when(disabled, |el| el.opacity(0.5).cursor_default())
                        .when(!disabled, |el| {
                            el.on_click(move |_, window, cx| {
                                state.update(cx, |s, cx| s.dismiss(window, cx));
                                on_click(window, cx);
                            })
                        })
                        .children(icon)
                        .child(label)
                        .into_any_element()
                }
            });
            div().flex().flex_col().w_full().children(children)
        })
}
