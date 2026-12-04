//! ≈ `components/ui/alert-dialog.tsx` + `components/shared/dialog-action.tsx`.
//!
//! Diálogo modal de confirmación pintado sobre toda a ventá. A vista que o usa
//! garda se está aberto e pásalle os callbacks.

use std::rc::Rc;

use gpui_kit::*;

use crate::components::ui::button::{Button, Variant};
use crate::globals::{color, radius};

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct AlertDialog {
    title: SharedString,
    description: SharedString,
    destructive: bool,
    on_cancel: Handler,
    on_confirm: Handler,
}

impl AlertDialog {
    /// `DialogAction`: por defecto `type="destructive"`.
    pub fn new(title: impl Into<SharedString>, description: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            description: description.into(),
            destructive: true,
            on_cancel: Rc::new(|_, _| {}),
            on_confirm: Rc::new(|_, _| {}),
        }
    }

    /// `type="default"`
    pub fn default_type(mut self) -> Self {
        self.destructive = false;
        self
    }

    pub fn on_cancel(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Rc::new(f);
        self
    }

    pub fn on_confirm(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_confirm = Rc::new(f);
        self
    }

    pub fn render(self, window: &Window) -> impl IntoElement {
        let viewport = window.viewport_size();
        let (on_cancel, on_confirm) = (self.on_cancel.clone(), self.on_confirm.clone());
        deferred(
            anchored().position(point(px(0.), px(0.))).child(
                // `AlertDialogOverlay`: `fixed inset-0 bg-black/10 backdrop-blur-xs`
                div()
                    .id("alert-dialog-overlay")
                    .occlude()
                    .w(viewport.width)
                    .h(viewport.height)
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(hsla(0., 0., 0., 0.1))
                    .child(
                        // `AlertDialogContent`: `max-w-lg gap-4 rounded-xl bg-popover p-6 ring-1 ring-foreground/10`
                        div()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .w(px(512.))
                            .p_6()
                            .rounded(radius::xl())
                            .bg(color::card())
                            .text_color(color::foreground())
                            .border_1()
                            .border_color(color::alpha(color::foreground(), 0.1))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(div().text_lg().font_weight(FontWeight::MEDIUM).child(self.title))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(color::muted_foreground())
                                            .child(self.description),
                                    ),
                            )
                            // `AlertDialogFooter`: `-mx-6 -mb-6 border-t bg-muted/50 p-6 sm:flex-row sm:justify-end`
                            .child(
                                div()
                                    .flex()
                                    .justify_end()
                                    .gap_2()
                                    .mx(px(-24.))
                                    .mb(px(-24.))
                                    .p_6()
                                    .border_t_1()
                                    .border_color(color::border())
                                    .bg(color::alpha(color::muted(), 0.5))
                                    .rounded_b(radius::xl())
                                    .child(
                                        Button::new("alert-cancel")
                                            .variant(Variant::Outline)
                                            .on_click(move |_, window, cx| on_cancel(window, cx))
                                            .child("Cancel"),
                                    )
                                    .child(
                                        Button::new("alert-confirm")
                                            .variant(if self.destructive {
                                                Variant::Destructive
                                            } else {
                                                Variant::Default
                                            })
                                            .on_click(move |_, window, cx| on_confirm(window, cx))
                                            .child("Confirm"),
                                    ),
                            ),
                    ),
            ),
        )
        .with_priority(2)
    }
}
