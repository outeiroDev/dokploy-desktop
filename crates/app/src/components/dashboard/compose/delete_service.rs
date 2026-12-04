//! ≈ `components/dashboard/compose/delete-service.tsx`: borrar un servizo de calquera
//! tipo escribindo `<name>/<appName>` para confirmar.

use dokploy_api::schema::ServiceKind;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon, trash_2};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::router::{self, Route};
use crate::utils::api;

/// O disparador: `Button variant="ghost" size="icon"` co `Trash2`.
pub fn trigger(on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Button {
    Button::new("delete-service")
        .variant(Variant::Ghost)
        .size(Size::Icon)
        .on_click(on_click)
        .child(trash_2().text_color(color::primary()))
}

/// Datos do servizo que ten a páxina (`data?.name`, `data?.appName`, estado).
pub struct Target {
    pub kind: ServiceKind,
    pub id: String,
    pub name: String,
    pub app_name: String,
    /// `applicationStatus === "running"` / `composeStatus === "running"`
    pub running: bool,
    pub project_id: String,
    pub environment_id: String,
}

pub struct DeleteService {
    target: Target,
    project_name: Entity<InputState>,
    delete_volumes: bool,
    error: Option<String>,
    pending: bool,
}

pub fn open(target: Target, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| DeleteService {
        target,
        project_name: cx.new(|cx| InputState::new(window, cx).placeholder("Enter compose name to confirm")),
        delete_volumes: false,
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
    fn expected(&self) -> String {
        format!("{}/{}", self.target.name, self.target.app_name)
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending || self.target.running {
            return;
        }
        let expected = self.expected();
        if self.project_name.read(cx).value().as_ref() != expected {
            self.error = Some(format!("Project name must match \"{expected}\""));
            cx.notify();
            return;
        }
        self.error = None;
        self.pending = true;
        cx.notify();

        let kind = self.target.kind;
        // application/compose usan `delete`; as bases de datos, `remove`.
        let procedure = match kind {
            ServiceKind::Application | ServiceKind::Compose => format!("{}.delete", kind.router()),
            _ => format!("{}.remove", kind.router()),
        };
        let mut input = serde_json::Map::new();
        input.insert(kind.id_field().into(), self.target.id.clone().into());
        input.insert("deleteVolumes".into(), self.delete_volumes.into());
        let request = api::call(cx, move |c| async move {
            c.mutate::<_, serde_json::Value>(&procedure, &input).await
        });
        let (project_id, environment_id) = (self.target.project_id.clone(), self.target.environment_id.clone());
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(deleted) => {
                        let env = deleted.get("environment");
                        let pick = |key: &str, fallback: &str| {
                            env.and_then(|e| e.get(key))
                                .and_then(|v| v.as_str())
                                .unwrap_or(fallback)
                                .to_string()
                        };
                        let route = Route::Environment {
                            project_id: pick("projectId", &project_id),
                            environment_id: pick("environmentId", &environment_id),
                        };
                        sonner::success("Service deleted successfully", None, cx);
                        window.close_dialog(cx);
                        router::navigate(route, window, cx);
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
        let expected = self.expected();
        let copy_value = expected.clone();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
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
                                    .id("copy-service-name")
                                    .cursor_pointer()
                                    .on_click(move |_, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(copy_value.clone()));
                                        sonner::success("Copied to clipboard. Be careful!", None, cx);
                                    })
                                    .child(
                                        badge(BadgeVariant::Outline, expected)
                                            .p_2()
                                            .rounded(radius::md())
                                            .mx_1()
                                            .child(icon(Lucide::Copy).ml_1().text_color(color::muted_foreground())),
                                    ),
                            )
                            .child("in the box below:"),
                    )
                    .child(
                        Input::new(&self.project_name)
                            .h_10()
                            .rounded(radius::lg())
                            .border_color(color::input())
                            .bg(color::alpha(color::input(), 0.3)),
                    )
                    .when_some(self.error.clone(), |el, e| {
                        el.child(div().text_sm().text_color(color::destructive()).child(e))
                    }),
            )
            .when(self.target.kind == ServiceKind::Compose, |el| {
                el.child(
                    Checkbox::new("delete-volumes")
                        .label("Delete volumes associated with this compose")
                        .checked(self.delete_volumes)
                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                            this.delete_volumes = *checked;
                            cx.notify();
                        })),
                )
            })
            .when(self.target.running, |el| {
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
                        Button::new("delete-service-cancel")
                            .variant(Variant::Secondary)
                            .on_click(|_, window, cx| window.close_dialog(cx))
                            .child("Cancel"),
                    )
                    .child(
                        Button::new("delete-service-confirm")
                            .variant(Variant::Destructive)
                            .loading(self.pending)
                            .disabled(self.target.running)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .child("Confirm"),
                    ),
            )
    }
}
