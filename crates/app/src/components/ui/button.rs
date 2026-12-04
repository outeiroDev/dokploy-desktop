//! ≈ `components/ui/button.tsx` (`buttonVariants`).

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::globals::{color, radius};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    /// `bg-primary text-primary-foreground hover:bg-primary/80`
    Default,
    /// `dark:border-input dark:bg-input/30 dark:hover:bg-input/50`
    Outline,
    /// `bg-secondary hover:bg-[color-mix(secondary, foreground 5%)]`
    Secondary,
    /// `dark:hover:bg-muted/50`
    Ghost,
    /// `bg-destructive/10 text-destructive dark:bg-destructive/20`
    Destructive,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Size {
    /// `h-10 gap-1.5 px-4 py-2`
    Default,
    /// `h-9 gap-1.5 px-3`
    Sm,
    /// `size-10`
    Icon,
    /// `size-9 rounded-[min(var(--radius-md),12px)]`
    IconSm,
    /// `size-7` (o `SidebarTrigger`)
    IconXs,
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    variant: Variant,
    size: Size,
    full_width: bool,
    disabled: bool,
    loading: bool,
    /// Aberto como trigger dun popover (`aria-expanded`).
    selected: bool,
    style: StyleRefinement,
    on_click: Option<ClickHandler>,
    children: Vec<AnyElement>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            variant: Variant::Default,
            size: Size::Default,
            full_width: false,
            disabled: false,
            loading: false,
            selected: false,
            style: StyleRefinement::default(),
            on_click: None,
            children: Vec::new(),
        }
    }

    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// `w-full`
    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    /// `disabled:pointer-events-none disabled:opacity-50`
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// `isLoading`: spinner e sen clics.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

/// Clases extra (`className`): sobrescriben as da variante.
impl Styled for Button {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Para usalo como trigger de `Popover` (gpui-kit pide `Selectable`).
impl gpui_kit::base::Selectable for Button {
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.selected
    }
}

impl ParentElement for Button {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Button {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let base = div()
            .id(self.id)
            .relative()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .rounded(radius::lg())
            .border_1()
            .border_color(transparent_black())
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .cursor_pointer()
            .when(self.full_width, |el| el.w_full());

        let sized = match self.size {
            Size::Default => base.h_10().gap_1p5().px_4().py_2(),
            Size::Sm => base.h_9().gap_1p5().px_3(),
            Size::Icon => base.size_10(),
            Size::IconSm => base.size_9().rounded(radius::md()),
            Size::IconXs => base.size_7().rounded(radius::md()),
        };

        let styled = match self.variant {
            Variant::Default => sized
                .bg(color::primary())
                .text_color(color::primary_foreground())
                .hover(|s| s.bg(color::alpha(color::primary(), 0.8))),
            Variant::Outline => sized
                .border_color(color::input())
                .bg(color::alpha(color::input(), if self.selected { 0.5 } else { 0.3 }))
                .hover(|s| s.bg(color::alpha(color::input(), 0.5))),
            Variant::Secondary => sized
                .bg(color::secondary())
                .text_color(color::foreground())
                .hover(|s| s.bg(color::secondary_hover())),
            Variant::Ghost => sized.hover(|s| s.bg(color::alpha(color::muted(), 0.5))),
            Variant::Destructive => sized
                .bg(color::alpha(color::destructive(), 0.2))
                .text_color(color::destructive())
                .hover(|s| s.bg(color::alpha(color::destructive(), 0.3))),
        };

        let inactive = self.disabled || self.loading;
        let mut el = styled
            .when(inactive, |el| el.opacity(0.5).cursor_default())
            .when(self.loading, |el| {
                el.child(
                    crate::components::ui::icon::icon(crate::components::ui::icon::Lucide::LoaderCircle)
                        .with_animation(
                            "button-loading",
                            Animation::new(std::time::Duration::from_secs(1)).repeat(),
                            |icon, delta| icon.rotate(percentage(delta)),
                        ),
                )
            })
            .when_some(self.on_click.filter(|_| !inactive), |el, handler| {
                el.on_click(move |event, window, cx| handler(event, window, cx))
            })
            .children(self.children);
        el.style().refine(&self.style);
        el
    }
}
