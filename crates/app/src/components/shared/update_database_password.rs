//! ≈ `components/shared/update-database-password.tsx`: botón co lapis e diálogo para cambiar
//! o contrasinal (ou o de root) da base de datos.

use std::future::Future;
use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::shared::form;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::color;

/// `onUpdatePassword(newPassword)`: devolve o future da mutation.
pub type OnUpdate = Rc<dyn Fn(String, &mut App) -> std::pin::Pin<Box<dyn Future<Output = anyhow::Result<()>>>>>;

/// `/^[a-zA-Z0-9@#%^&*()_+\-=[\]{}|;:,.<>?~`]*$/`
fn valid_chars(password: &str) -> bool {
    password
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "@#%^&*()_+-=[]{}|;:,.<>?~`".contains(c))
}

/// Validación do `updatePasswordSchema`: erros de `password` e `confirmPassword`.
fn validate(password: &str, confirm: &str) -> (Option<&'static str>, Option<&'static str>) {
    let password_error = if password.is_empty() {
        Some("Password is required")
    } else if !valid_chars(password) {
        Some("Password contains invalid characters. Please avoid: $ ! ' \" \\ / and space characters")
    } else {
        None
    };
    let confirm_error = if confirm.is_empty() {
        Some("Please confirm the password")
    } else if password_error.is_none() && password != confirm {
        Some("Passwords do not match")
    } else {
        None
    };
    (password_error, confirm_error)
}

pub struct UpdateDatabasePassword {
    label: &'static str,
    password: Entity<InputState>,
    confirm: Entity<InputState>,
    errors: (Option<&'static str>, Option<&'static str>),
    error: Option<SharedString>,
    pending: bool,
    on_update: OnUpdate,
}

/// `<Button variant="ghost" size="icon"><PenBox className="size-3.5 text-muted-foreground" /></Button>`
pub fn trigger(id: impl Into<ElementId>, label: &'static str, on_update: OnUpdate) -> Button {
    Button::new(id)
        .variant(Variant::Ghost)
        .size(Size::Icon)
        .on_click(move |_, window, cx| open(label, on_update.clone(), window, cx))
        .child(icon(Lucide::SquarePen).size_3p5().text_color(color::muted_foreground()))
}

fn open(label: &'static str, on_update: OnUpdate, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| UpdateDatabasePassword {
        label,
        password: cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder(format!("Enter new {}", label.to_lowercase()))
        }),
        confirm: cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder(format!("Confirm new {}", label.to_lowercase()))
        }),
        errors: (None, None),
        error: None,
        pending: false,
        on_update,
    });
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(512.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(format!("Update {label}")))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child(format!("Enter the new {} for the database", label.to_lowercase())),
                    ),
            )
            .child(view.clone())
    });
}

impl UpdateDatabasePassword {
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let password = form::value(&self.password, cx);
        let confirm = form::value(&self.confirm, cx);
        self.errors = validate(&password, &confirm);
        if self.errors != (None, None) {
            cx.notify();
            return;
        }
        self.pending = true;
        self.error = None;
        cx.notify();
        let request = (self.on_update)(password, cx);
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => window.close_dialog(cx),
                    Err(err) => {
                        let raw = format!("{err:#}");
                        this.error = Some(if raw.contains("No running container found") {
                            "The database container is not running. Please start the service before changing the password.".into()
                        } else {
                            raw.into()
                        });
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for UpdateDatabasePassword {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lower = self.label.to_lowercase();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(alert_block(
                AlertType::Warning,
                format!(
                    "This will change the {lower} both in the running database container and in Dokploy. The container must be running for this operation to succeed."
                ),
            ))
            .child(form::item(
                form::label(format!("New {}", self.label)),
                form::input(&self.password),
                None,
                self.errors.0.map(Into::into),
            ))
            .child(form::item(
                form::label(format!("Confirm {}", self.label)),
                form::input(&self.confirm),
                None,
                self.errors.1.map(Into::into),
            ))
            .child(
                div().flex().justify_end().child(
                    Button::new("update-password")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child("Update"),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::validate;

    #[test]
    fn password_schema() {
        assert_eq!(validate("", ""), (Some("Password is required"), Some("Please confirm the password")));
        assert!(validate("a b", "a b").0.is_some());
        assert_eq!(validate("abc", "abd"), (None, Some("Passwords do not match")));
        assert_eq!(validate("Abc@123", "Abc@123"), (None, None));
    }
}
