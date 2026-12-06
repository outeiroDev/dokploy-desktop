//! ≈ `components/dashboard/application/advanced/general/add-command.tsx`:
//! comando e argumentos co que arranca o contedor.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Map, Value};

use crate::components::dashboard::application::advanced::input_list::InputList;
use crate::components::dashboard::application::advanced::{ServiceData, reload, update_service};
use crate::components::dashboard::shared::layout;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, form};
use crate::utils::api::OnError;
use crate::utils::api;

pub struct AddCommand {
    service: Entity<ServiceData>,
    command: Entity<gpui_kit::component::input::InputState>,
    args: InputList,
    args_error: Option<SharedString>,
    pending: bool,
    _observe: Subscription,
}

impl AddCommand {
    pub fn new(service: Entity<ServiceData>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let command = form::input_state("/bin/sh", window, cx);
        let observe = cx.observe_in(&service, window, |this, _, window, cx| this.reset(window, cx));
        let mut this = Self {
            service,
            command,
            args: InputList::new(("-c", "echo Hello World")),
            args_error: None,
            pending: false,
            _observe: observe,
        };
        this.reset(window, cx);
        this
    }

    /// `form.reset({ command, args })` cando chegan os datos.
    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let service = self.service.read(cx);
        if service.data.is_none() {
            return;
        }
        let command = service.field("command").and_then(Value::as_str).unwrap_or_default().to_string();
        let args: Vec<String> = service
            .field("args")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default();
        form::set_value(&self.command, command, window, cx);
        self.args.reset(&args, window, cx);
        cx.notify();
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let args = self.args.values(cx);
        // `z.string().min(1, "Argument cannot be empty")`
        if args.iter().any(String::is_empty) {
            self.args_error = Some("Argument cannot be empty".into());
            cx.notify();
            return;
        }
        self.args_error = None;
        let mut fields = Map::new();
        fields.insert("command".into(), form::value(&self.command, cx).into());
        fields.insert("args".into(), args.into_iter().filter(|a| !a.is_empty()).collect::<Vec<_>>().into());
        self.pending = true;
        cx.notify();
        let request = update_service(&self.service, fields, cx);
        api::mutate(
            request,
            "Command Updated",
            OnError::Toast("Error updating the command"),
            window,
            cx,
            |this, ok, _, cx| {
                this.pending = false;
                if ok {
                    reload(&this.service, cx);
                }
            },
        );
    }
}

impl Render for AddCommand {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _ = window;
        let rows = self.args.rows.iter().enumerate().map(|(ix, state)| {
            div()
                .flex()
                .gap_2()
                .child(div().flex_1().child(form::input(state)))
                .child(
                    Button::new(("remove-arg", ix))
                        .variant(Variant::Destructive)
                        .size(Size::Icon)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.args.remove(ix);
                            cx.notify();
                        }))
                        .child(crate::components::ui::icon::trash_2()),
                )
        });

        layout::card()
            .child(
                card::card_header()
                    .flex_row()
                    .justify_between()
                    .child(layout::header_text(
                        "Run Command",
                        "Run a custom command in the container after the application initialized",
                    )),
            )
            .child(
                card::card_content().flex().flex_col().gap_4().child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .w_full()
                        .child(form::field(form::label("Command"), form::input(&self.command), None, None))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(form::label("Arguments (Args)"))
                                        .child(
                                            Button::new("add-arg")
                                                .variant(Variant::Outline)
                                                .size(Size::Sm)
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.args.push("", window, cx);
                                                    cx.notify();
                                                }))
                                                .child(icon(Lucide::Plus).mr_1())
                                                .child("Add Argument"),
                                        ),
                                )
                                .when(self.args.rows.is_empty(), |el| {
                                    el.child(form::description(
                                        "No arguments added yet. Click \"Add Argument\" to add one.",
                                    ))
                                })
                                .children(rows)
                                .when_some(self.args_error.clone(), |el, e| el.child(form::message(e))),
                        )
                        .child(
                            div().flex().justify_end().child(
                                Button::new("save-command")
                                    .loading(self.pending)
                                    .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                                    .child("Save"),
                            ),
                        ),
                ),
            )
    }
}
