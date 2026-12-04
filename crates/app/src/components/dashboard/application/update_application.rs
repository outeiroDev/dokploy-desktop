//! ≈ `components/dashboard/application/update-application.tsx`: diálogo
//! "Modify Application" (nome e descrición).

use dokploy_api::routers::application;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputState, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::form;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::{Callback, api};

/// O disparador: `Button variant="ghost" size="icon"` co `PenBoxIcon`.
pub fn trigger(on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Button {
    Button::new("update-application")
        .variant(Variant::Ghost)
        .size(Size::Icon)
        .on_click(on_click)
        .child(icon(Lucide::SquarePen).size_3p5().text_color(color::primary()))
}

pub struct UpdateApplication {
    application_id: String,
    name: Entity<InputState>,
    description: Entity<TextareaState>,
    name_error: Option<&'static str>,
    error: Option<SharedString>,
    pending: bool,
    on_saved: Callback,
}

/// Abre o diálogo cos valores actuais.
pub fn open(
    application_id: String,
    name: String,
    description: String,
    on_saved: Callback,
    window: &mut Window,
    cx: &mut App,
) {
    let view = cx.new(|cx| {
        let name_state = form::input_state("Vandelay Industries", window, cx);
        name_state.update(cx, |s, cx| s.set_value(name, window, cx));
        let description_state = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Description about your project...")
                .rows(3)
        });
        description_state.update(cx, |s, cx| s.set_value(description, window, cx));
        UpdateApplication {
            application_id,
            name: name_state,
            description: description_state,
            name_error: None,
            error: None,
            pending: false,
            on_saved,
        }
    });
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(512.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Modify Application"))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child("Update the application data"),
                    ),
            )
            .child(view.clone())
    });
}

impl UpdateApplication {
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let name = self.name.read(cx).value().to_string();
        // `updateApplicationSchema`: `name: z.string().min(1)`
        if name.trim().is_empty() {
            self.name_error = Some("Name is required");
            cx.notify();
            return;
        }
        self.name_error = None;
        self.error = None;
        self.pending = true;
        cx.notify();
        let input = serde_json::json!({
            "applicationId": self.application_id,
            "name": name,
            "description": self.description.read(cx).value().to_string(),
        });
        let request = api::call(cx, move |c| async move { application::update(&c, &input).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Application updated successfully", None, cx);
                        (this.on_saved)(window, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        this.error = Some(format!("{err:#}").into());
                        sonner::error("Error updating the Application", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for UpdateApplication {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(form::text_field("Name", &self.name, self.name_error))
            .child(
                form::item().child(form::label("Description")).child(
                    Textarea::new(&self.description)
                        .min_h(px(80.))
                        .rounded(radius::lg())
                        .border_color(color::input())
                        .bg(color::alpha(color::input(), 0.3)),
                ),
            )
            .child(
                div().flex().justify_end().child(
                    Button::new("update-application-submit")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child("Update"),
                ),
            )
    }
}
