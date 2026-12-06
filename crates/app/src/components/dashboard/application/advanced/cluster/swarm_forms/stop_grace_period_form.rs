//! ≈ `swarm-forms/stop-grace-period-form.tsx` (`stopGracePeriodSwarm`: número ou `null`).

use gpui_kit::component::input::InputState;
use gpui_kit::*;
use serde_json::Value;

use super::{actions, save};
use crate::components::dashboard::application::advanced::{ServiceData, json_number_text, parse_number};
use crate::components::ui::form;
use crate::utils::api::OnError;

pub struct StopGracePeriodForm {
    service: Entity<ServiceData>,
    value: Entity<InputState>,
    error: Option<SharedString>,
    pending: bool,
}

impl StopGracePeriodForm {
    pub fn new(service: Entity<ServiceData>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let value = form::input_state("30000000000", window, cx);
        let current = service.read(cx).field("stopGracePeriodSwarm").cloned();
        form::set_value(&value, json_number_text(current.as_ref()), window, cx);
        Self {
            service,
            value,
            error: None,
            pending: false,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = match parse_number(&form::value(&self.value, cx)) {
            Ok(v) => v.unwrap_or(Value::Null),
            Err(e) => {
                self.error = Some(e);
                cx.notify();
                return;
            }
        };
        self.error = None;
        self.pending = true;
        cx.notify();
        save(
            &self.service,
            "stopGracePeriodSwarm",
            value,
            ("Stop grace period updated successfully", OnError::Toast("Error updating stop grace period")),
            window,
            cx,
            |this, _| this.pending = false,
        );
    }
}

impl Render for StopGracePeriodForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(form::label("Stop Grace Period (nanoseconds)"))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(form::description("Time to wait before forcefully killing the container"))
                            .child(form::description("Examples: 30000000000 (30s), 120000000000 (2m)")),
                    )
                    .child(form::input(&self.value))
                    .children(self.error.clone().map(form::message)),
            )
            .child(actions(
                "Save Stop Grace Period",
                self.pending,
                cx,
                |this: &mut Self, window, cx| {
                    this.error = None;
                    form::set_value(&this.value, "", window, cx);
                },
                |this, window, cx| this.submit(window, cx),
            ))
    }
}
