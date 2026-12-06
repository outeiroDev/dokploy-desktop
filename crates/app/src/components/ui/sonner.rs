//! ≈ `components/ui/sonner.tsx` (`toast`, `toast.promise`): avisos abaixo á dereita.
//!
//! `Toaster` é unha vista global que pinta o layout. Úsase con `sonner::loading`,
//! `sonner::success`, `sonner::error`, `sonner::warning`, `sonner::info` (e `resolve`
//! para pasar un `loading` a éxito/erro). Dokploy monta `<Toaster richColors />`
//! (`routes/__root.tsx`): cada tipo leva as cores "rich" de sonner no tema escuro.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Loading,
    Success,
    Error,
    Warning,
    Info,
    /// `toast.message` (sen icona)
    Message,
}

/// Sonner pecha os avisos aos 4 s.
const DEFAULT_DURATION: Duration = Duration::from_secs(4);

/// `richColors` de sonner (`[data-sonner-theme='dark']`): fondo, borde e texto.
/// `Loading` non ten variante rich e usa `--normal-*` (popover).
fn rich_colors(kind: Kind) -> (Hsla, Hsla, Hsla) {
    let c = |h: f32, s: f32, l: f32| hsla(h / 360., s / 100., l / 100., 1.);
    match kind {
        Kind::Loading | Kind::Message => (color::card(), color::border(), color::foreground()),
        Kind::Success => (c(150., 100., 6.), c(147., 100., 12.), c(150., 86., 65.)),
        Kind::Info => (c(215., 100., 6.), c(223., 43., 17.), c(216., 87., 65.)),
        Kind::Warning => (c(64., 100., 6.), c(60., 100., 9.), c(46., 87., 65.)),
        Kind::Error => (c(358., 76., 10.), c(357., 89., 16.), c(358., 100., 81.)),
    }
}

struct Toast {
    id: usize,
    kind: Kind,
    title: SharedString,
    description: Option<SharedString>,
}

#[derive(Default)]
pub struct Toaster {
    toasts: Vec<Toast>,
    next_id: usize,
}

struct GlobalToaster(Entity<Toaster>);

impl Global for GlobalToaster {}

/// O `<Toaster />` da app (créase a primeira vez).
pub fn toaster(cx: &mut App) -> Entity<Toaster> {
    if let Some(g) = cx.try_global::<GlobalToaster>() {
        return g.0.clone();
    }
    let toaster = cx.new(|_| Toaster::default());
    cx.set_global(GlobalToaster(toaster.clone()));
    toaster
}

fn push(
    kind: Kind,
    title: SharedString,
    description: Option<SharedString>,
    duration: Duration,
    cx: &mut App,
) -> usize {
    toaster(cx).update(cx, |t, cx| {
        let id = t.next_id;
        t.next_id += 1;
        t.toasts.push(Toast {
            id,
            kind,
            title,
            description,
        });
        if kind != Kind::Loading {
            t.dismiss_later(id, duration, cx);
        }
        cx.notify();
        id
    })
}

pub fn loading(title: impl Into<SharedString>, cx: &mut App) -> usize {
    push(Kind::Loading, title.into(), None, DEFAULT_DURATION, cx)
}

pub fn success(title: impl Into<SharedString>, description: Option<SharedString>, cx: &mut App) -> usize {
    push(Kind::Success, title.into(), description, DEFAULT_DURATION, cx)
}

pub fn error(title: impl Into<SharedString>, cx: &mut App) -> usize {
    push(Kind::Error, title.into(), None, DEFAULT_DURATION, cx)
}

/// `toast.warning(title, { description })`
pub fn warning(title: impl Into<SharedString>, description: Option<SharedString>, cx: &mut App) -> usize {
    push(Kind::Warning, title.into(), description, DEFAULT_DURATION, cx)
}

/// `toast.warning(title, { description, duration })`
pub fn warning_for(
    title: impl Into<SharedString>,
    description: Option<SharedString>,
    duration: Duration,
    cx: &mut App,
) -> usize {
    push(Kind::Warning, title.into(), description, duration, cx)
}

/// `toast.info(title)`
pub fn info(title: impl Into<SharedString>, cx: &mut App) -> usize {
    push(Kind::Info, title.into(), None, DEFAULT_DURATION, cx)
}

/// `toast.error(title, { description })`
pub fn error_with(title: impl Into<SharedString>, description: Option<SharedString>, cx: &mut App) -> usize {
    push(Kind::Error, title.into(), description, DEFAULT_DURATION, cx)
}

/// `toast.message(title)`
pub fn message(title: impl Into<SharedString>, cx: &mut App) -> usize {
    push(Kind::Message, title.into(), None, DEFAULT_DURATION, cx)
}

/// `toast.promise`: converte o aviso `loading` en éxito ou erro.
pub fn resolve(id: usize, kind: Kind, title: impl Into<SharedString>, cx: &mut App) {
    let title = title.into();
    toaster(cx).update(cx, |t, cx| {
        if let Some(toast) = t.toasts.iter_mut().find(|t| t.id == id) {
            toast.kind = kind;
            toast.title = title;
        }
        t.dismiss_later(id, DEFAULT_DURATION, cx);
        cx.notify();
    });
}

impl Toaster {
    fn dismiss_later(&self, id: usize, duration: Duration, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(duration).await;
            this.update(cx, |t, cx| {
                t.toasts.retain(|t| t.id != id);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for Toaster {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if self.toasts.is_empty() {
            return div().into_any_element();
        }
        let viewport = window.viewport_size();
        let list = div()
            .flex()
            .flex_col()
            .gap_2()
            .w(px(356.))
            .children(self.toasts.iter().map(|toast| {
                // Iconas de `components/ui/sonner.tsx` (`icons={{ ... }}`).
                let glyph = match toast.kind {
                    Kind::Message => None,
                    Kind::Loading => Some(Lucide::LoaderCircle),
                    Kind::Success => Some(Lucide::CircleCheck),
                    Kind::Info => Some(Lucide::Info),
                    Kind::Warning => Some(Lucide::TriangleAlert),
                    Kind::Error => Some(Lucide::OctagonX),
                };
                let (bg, border, text) = rich_colors(toast.kind);
                let tint = if toast.kind == Kind::Loading { color::muted_foreground() } else { text };
                div()
                    .flex()
                    .items_start()
                    .gap_1p5()
                    .p_4()
                    .rounded(radius::lg())
                    .bg(bg)
                    .border_1()
                    .border_color(border)
                    .shadow_lg()
                    .text_sm()
                    .text_color(text)
                    .when_some(glyph, |el, glyph| el.child(div().pt(px(2.)).child(icon(glyph).text_color(tint))))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .min_w_0()
                            .child(div().font_weight(FontWeight::MEDIUM).child(toast.title.clone()))
                            .when_some(toast.description.clone(), |el, d| {
                                // Con `richColors` a descrición herda a cor do aviso.
                                let tint = if toast.kind == Kind::Loading { color::muted_foreground() } else { text };
                                el.child(div().text_color(tint).child(d))
                            }),
                    )
            }));
        deferred(
            anchored()
                .position(point(viewport.width - px(356. + 32.), px(0.)))
                .child(div().h(viewport.height).flex().flex_col().justify_end().pb_8().child(list)),
        )
        .with_priority(3)
        .into_any_element()
    }
}
