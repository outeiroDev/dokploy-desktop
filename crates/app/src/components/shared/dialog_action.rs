//! ≈ `components/shared/dialog-action.tsx` + os `toast` de sonner:
//! confirmación antes dunha acción e o resultado como notificación.

use std::future::Future;
use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::ButtonVariant;
use gpui_kit::component::notification::Notification;
use gpui_kit::*;

/// `<DialogAction title description onClick>`: pide confirmación e executa `on_confirm`.
pub fn confirm(
    window: &mut Window,
    cx: &mut App,
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    on_confirm: impl Fn(&mut Window, &mut App) + 'static,
) {
    let (title, description) = (title.into(), description.into());
    let on_confirm = Rc::new(on_confirm);
    window.open_alert_dialog(cx, move |alert, _, _| {
        let on_confirm = on_confirm.clone();
        alert
            .confirm()
            .title(title.clone())
            .description(description.clone())
            .ok_text("Confirm")
            .on_ok(move |_, window, cx| {
                on_confirm(window, cx);
                true
            })
    });
}

/// `<DialogAction type="destructive">`: como `confirm`, co botón "Confirm" en vermello.
pub fn confirm_destructive(
    window: &mut Window,
    cx: &mut App,
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    on_confirm: impl Fn(&mut Window, &mut App) + 'static,
) {
    let (title, description) = (title.into(), description.into());
    let on_confirm = Rc::new(on_confirm);
    window.open_alert_dialog(cx, move |alert, _, _| {
        let on_confirm = on_confirm.clone();
        alert
            .confirm()
            .title(title.clone())
            .description(description.clone())
            .ok_text("Confirm")
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, window, cx| {
                on_confirm(window, cx);
                true
            })
    });
}

/// `toast.success(message)`
pub fn success(window: &mut Window, cx: &mut App, message: impl Into<SharedString>) {
    window.push_notification(Notification::success(message), cx);
}

/// `toast.error(title, { description })`
pub fn error(window: &mut Window, cx: &mut App, title: impl Into<SharedString>, description: impl Into<SharedString>) {
    window.push_notification(Notification::error(description).title(title), cx);
}

/// Executa unha mutation e amosa o toast de éxito ou de erro; `on_done` corre só se vai ben.
pub fn run<Fut>(
    window: &mut Window,
    cx: &mut App,
    request: Fut,
    success_message: impl Into<SharedString>,
    error_title: impl Into<SharedString>,
    on_done: impl FnOnce(&mut Window, &mut App) + 'static,
) where
    Fut: Future<Output = anyhow::Result<()>> + 'static,
{
    let (ok, err) = (success_message.into(), error_title.into());
    window
        .spawn(cx, async move |cx| {
            let result = request.await;
            cx.update(|window, cx| match result {
                Ok(()) => {
                    success(window, cx, ok);
                    on_done(window, cx);
                }
                Err(e) => error(window, cx, err, format!("{e:#}")),
            })
            .ok();
        })
        .detach();
}
