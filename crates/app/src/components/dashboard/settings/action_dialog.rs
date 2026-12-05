//! `<DialogAction>` cunha descrición rica (`description={<div>…</div>}`) e o botón
//! "Confirm" desactivable (`disabled`), como o usan as accións do servidor web.
//! `shared::dialog_action::confirm` só acepta texto.

use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use crate::components::ui::button::{Button, Variant};
use crate::globals::color;

pub struct ActionDialog {
    pub title: SharedString,
    /// `type="destructive"` (por defecto en Dokploy) ou `"default"`.
    pub destructive: bool,
    pub disabled: bool,
}

impl ActionDialog {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            destructive: true,
            disabled: false,
        }
    }

    pub fn default_type(mut self) -> Self {
        self.destructive = false;
        self
    }

    pub fn destructive(mut self, destructive: bool) -> Self {
        self.destructive = destructive;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Abre o diálogo; `description` píntase en cada frame.
    pub fn open(
        self,
        description: impl Fn() -> AnyElement + 'static,
        on_confirm: impl Fn(&mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (title, destructive, disabled) = (self.title, self.destructive, self.disabled);
        let description = Rc::new(description);
        let on_confirm = Rc::new(on_confirm);
        window.open_alert_dialog(cx, move |alert, _, _| {
            let on_confirm = on_confirm.clone();
            alert
                .w(px(512.))
                .title(title.clone())
                .description(div().text_sm().text_color(color::muted_foreground()).child(description()))
                .footer(
                    div()
                        .flex()
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("action-dialog-cancel")
                                .variant(Variant::Outline)
                                .on_click(|_, window, cx| window.close_dialog(cx))
                                .child("Cancel"),
                        )
                        .child(
                            Button::new("action-dialog-confirm")
                                .variant(if destructive { Variant::Destructive } else { Variant::Default })
                                .disabled(disabled)
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    on_confirm(window, cx);
                                })
                                .child("Confirm"),
                        ),
                )
        });
    }
}
