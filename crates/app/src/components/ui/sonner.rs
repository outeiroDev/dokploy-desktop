//! ≈ `components/ui/sonner.tsx` (`toast`, `toast.promise`): avisos abaixo á dereita.
//!
//! `Toaster` é unha vista global que pinta o layout. Úsase con `sonner::loading`,
//! `sonner::success`, `sonner::error` (e `resolve` para pasar un `loading` a éxito/erro).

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
    /// `toast.warning`
    Warning,
    /// `toast.message` (sen icona)
    Message,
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

fn push(kind: Kind, title: SharedString, description: Option<SharedString>, cx: &mut App) -> usize {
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
            t.dismiss_later(id, cx);
        }
        cx.notify();
        id
    })
}

pub fn loading(title: impl Into<SharedString>, cx: &mut App) -> usize {
    push(Kind::Loading, title.into(), None, cx)
}

pub fn success(title: impl Into<SharedString>, description: Option<SharedString>, cx: &mut App) -> usize {
    push(Kind::Success, title.into(), description, cx)
}

pub fn error(title: impl Into<SharedString>, cx: &mut App) -> usize {
    push(Kind::Error, title.into(), None, cx)
}

/// `toast.error(title, { description })`
pub fn error_with(title: impl Into<SharedString>, description: impl Into<SharedString>, cx: &mut App) -> usize {
    push(Kind::Error, title.into(), Some(description.into()), cx)
}

/// `toast.warning(title, { description })`
pub fn warning(title: impl Into<SharedString>, description: Option<SharedString>, cx: &mut App) -> usize {
    push(Kind::Warning, title.into(), description, cx)
}

/// `toast.message(title)`
pub fn message(title: impl Into<SharedString>, cx: &mut App) -> usize {
    push(Kind::Message, title.into(), None, cx)
}

/// `toast.promise`: converte o aviso `loading` en éxito ou erro.
pub fn resolve(id: usize, kind: Kind, title: impl Into<SharedString>, cx: &mut App) {
    let title = title.into();
    toaster(cx).update(cx, |t, cx| {
        if let Some(toast) = t.toasts.iter_mut().find(|t| t.id == id) {
            toast.kind = kind;
            toast.title = title;
        }
        t.dismiss_later(id, cx);
        cx.notify();
    });
}

impl Toaster {
    /// Sonner pecha os avisos aos 4 s.
    fn dismiss_later(&self, id: usize, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(4)).await;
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
                let (glyph, tint) = match toast.kind {
                    Kind::Loading => (Some(Lucide::LoaderCircle), color::muted_foreground()),
                    Kind::Success => (Some(Lucide::CircleCheck), color::foreground()),
                    Kind::Error => (Some(Lucide::CircleX), color::foreground()),
                    Kind::Warning => (Some(Lucide::TriangleAlert), color::foreground()),
                    Kind::Message => (None, color::foreground()),
                };
                div()
                    .flex()
                    .items_start()
                    .gap_1p5()
                    .p_4()
                    .rounded(radius::lg())
                    .bg(color::card())
                    .border_1()
                    .border_color(color::border())
                    .shadow_lg()
                    .text_sm()
                    .text_color(color::foreground())
                    .when_some(glyph, |el, glyph| el.child(div().pt(px(2.)).child(icon(glyph).text_color(tint))))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .min_w_0()
                            .child(div().font_weight(FontWeight::MEDIUM).child(toast.title.clone()))
                            .when_some(toast.description.clone(), |el, d| {
                                el.child(div().text_color(color::muted_foreground()).child(d))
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
