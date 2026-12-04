//! ≈ `components/dashboard/compose/delete-service.tsx` (`DeleteService`) para as bases de
//! datos: o lixo da cabeceira e o diálogo que pide escribir `<name>/<appName>`.
//!
//! O de compose/application (con "Delete volumes") pórtao a feature de compose; aquí só
//! van as seis bases de datos (`<db>.remove`).

use dokploy_api::schema::ServiceKind;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::database::{self, DatabaseStore};
use super::form;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{self, Lucide};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::router::{self, Route};
use crate::utils::api;

/// Onde volver tras borrar (`/dashboard/project/$projectId/environment/$environmentId`).
#[derive(Clone)]
pub struct Target {
    pub kind: ServiceKind,
    pub id: String,
    pub project_id: String,
    pub environment_id: String,
}

/// `<Button variant="ghost" size="icon" className="group hover:bg-red-500/10">` co `Trash2`.
pub fn trigger(target: Target) -> Button {
    Button::new("delete-service")
        .variant(Variant::Ghost)
        .size(Size::Icon)
        .on_click(move |_, window, cx| open(target.clone(), window, cx))
        .child(icon::trash_2().text_color(color::primary()))
}

pub struct DeleteService {
    target: Target,
    store: Entity<DatabaseStore>,
    confirm: Entity<InputState>,
    error: Option<SharedString>,
    pending: bool,
    _sub: Subscription,
}

fn open(target: Target, window: &mut Window, cx: &mut App) {
    let store = DatabaseStore::get(target.kind, &target.id, cx);
    let view = cx.new(|cx| DeleteService {
        confirm: cx.new(|cx| InputState::new(window, cx).placeholder("Enter compose name to confirm")),
        _sub: cx.observe(&store, |_, _, cx| cx.notify()),
        store,
        target,
        error: None,
        pending: false,
    });
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(512.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Are you absolutely sure?"))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child(
                                "This action cannot be undone. This will permanently delete the service. If you are sure please enter the service name to delete this service.",
                            ),
                    ),
            )
            .child(view.clone())
    });
}

impl DeleteService {
    fn expected(&self, cx: &App) -> String {
        let data = self.store.read(cx).data.clone().unwrap_or_default();
        format!("{}/{}", data.name, data.app_name)
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let expected = self.expected(cx);
        if form::value(&self.confirm, cx) != expected {
            self.error = Some(format!("Project name must match \"{expected}\"").into());
            cx.notify();
            return;
        }
        self.error = None;
        self.pending = true;
        cx.notify();
        let Target {
            kind,
            id,
            project_id,
            environment_id,
        } = self.target.clone();
        let request = api::call(cx, move |c| async move { database::remove(&c, kind, &id).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(_) => {
                        window.close_dialog(cx);
                        sonner::success("Service deleted successfully", None, cx);
                        router::navigate(
                            Route::Environment {
                                project_id,
                                environment_id,
                            },
                            window,
                            cx,
                        );
                    }
                    Err(_) => {
                        sonner::error("Error deleting the service", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for DeleteService {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let expected = self.expected(cx);
        let running = self.store.read(cx).data.as_ref().and_then(|d| d.application_status.as_deref()) == Some("running");
        let copy = expected.clone();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(form::item(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child("To confirm, type")
                    .child(
                        div()
                            .id("delete-confirm-copy")
                            .cursor_pointer()
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                                sonner::success("Copied to clipboard. Be careful!", None, cx);
                            })
                            .child(
                                badge(BadgeVariant::Outline, expected)
                                    .p_2()
                                    .rounded(radius::md())
                                    .mx_1()
                                    .child(icon::icon(Lucide::Copy).ml_1().text_color(color::muted_foreground())),
                            ),
                    )
                    .child("in the box below:"),
                form::input(&self.confirm),
                None,
                self.error.clone(),
            ))
            .when(running, |el| {
                el.child(alert_block(
                    AlertType::Warning,
                    "Cannot delete the service while it is running. Please wait for the build to finish and then try again.",
                ))
            })
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("delete-cancel")
                            .variant(Variant::Secondary)
                            .on_click(|_, window, cx| window.close_dialog(cx))
                            .child("Cancel"),
                    )
                    .child(
                        Button::new("delete-confirm")
                            .variant(Variant::Destructive)
                            .loading(self.pending)
                            .disabled(running)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .child("Confirm"),
                    ),
            )
    }
}
