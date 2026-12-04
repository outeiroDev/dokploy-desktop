//! ≈ `components/dashboard/compose/advanced/add-command.tsx`: tarxeta "Run Command"
//! (comando propio en vez do `docker compose ...` por defecto e "Pull latest images").

use dokploy_api::routers::compose;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::advanced::form;
use crate::components::dashboard::application::form::switch_row;
use crate::components::dashboard::compose::compose_query::{self, ComposeQuery};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::{card, sonner};
use crate::utils::api;

pub struct AddCommandCompose {
    compose_id: String,
    query: Entity<ComposeQuery>,
    command: Entity<InputState>,
    pull_images: bool,
    /// `compose.getDefaultCommand`
    default_command: Option<String>,
    /// `(command, pullImages)` do último `form.reset`.
    loaded: Option<(String, bool)>,
    pending: bool,
    _sub: Subscription,
}

impl AddCommandCompose {
    pub fn new(compose_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = compose_query::get(&compose_id, cx);
        let mut this = Self {
            _sub: cx.observe_in(&query, window, |this, _, window, cx| this.reset(window, cx)),
            command: form::input_state("Custom command", window, cx),
            compose_id,
            query,
            pull_images: false,
            default_command: None,
            loaded: None,
            pending: false,
        };
        this.load_default_command(cx);
        this.reset(window, cx);
        this
    }

    fn load_default_command(&mut self, cx: &mut Context<Self>) {
        let id = self.compose_id.clone();
        let request = api::call(cx, move |c| async move { compose::get_default_command(&c, &id).await });
        cx.spawn(async move |this, cx| {
            if let Ok(command) = request.await {
                this.update(cx, |this, cx| {
                    this.default_command = Some(command);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// `form.reset({ command: data.command || "", pullImages: data.pullImages ?? false })`
    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(saved) = self
            .query
            .read(cx)
            .data()
            .map(|d| (d.command.clone().unwrap_or_default(), d.pull_images.unwrap_or(false)))
        else {
            return;
        };
        if self.loaded.as_ref() == Some(&saved) {
            return;
        }
        form::set(&self.command, saved.0.clone(), window, cx);
        self.pull_images = saved.1;
        self.loaded = Some(saved);
        cx.notify();
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        self.pending = true;
        cx.notify();
        let input = serde_json::json!({
            "composeId": self.compose_id,
            "command": form::value(&self.command, cx),
            "pullImages": self.pull_images,
        });
        let request = api::call(cx, move |c| async move { compose::update(&c, &input).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Command Updated", None, cx);
                        this.load_default_command(cx);
                        compose_query::refetch(&this.query, cx);
                    }
                    Err(_) => {
                        sonner::error("Error updating the command", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for AddCommandCompose {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_compose = self.query.read(cx).data().and_then(|d| d.compose_type.as_deref()) == Some("docker-compose");
        let pull_images = self.pull_images;
        let default_command = self.default_command.clone().unwrap_or_default();

        form::card()
            .child(
                card::card_header()
                    .flex_row()
                    .justify_between()
                    .child(form::header_text("Run Command", "Override a custom command to the compose file")),
            )
            .child(
                card::card_content().flex().flex_col().gap_4().child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .w_full()
                        .child(alert_block(
                            AlertType::Warning,
                            div().child(form::rich(&[
                                (
                                    "Modifying the default command may affect deployment stability, impacting logs and monitoring. Proceed carefully and test thoroughly. By default, the command starts with ",
                                    false,
                                ),
                                ("docker", true),
                                (".", false),
                            ])),
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_4()
                                .when(is_compose, |el| {
                                    el.child(switch_row(
                                        "compose-pull-images",
                                        "Pull latest images on deploy",
                                        div().child(form::rich(&[
                                            ("Adds ", false),
                                            ("--pull always", true),
                                            (
                                                " to the default command so every deploy fetches the newest image for each tag. Has no effect when a custom command is set.",
                                                false,
                                            ),
                                        ])),
                                        pull_images,
                                        false,
                                        cx.listener(move |this, _, _, cx| {
                                            this.pull_images = !pull_images;
                                            cx.notify();
                                        }),
                                    ))
                                })
                                .child(form::item(
                                    Some(form::label("Command").into_any_element()),
                                    form::input(&self.command),
                                    None,
                                    None,
                                ).child(form::description(format!("Default Command ({default_command})")))),
                        )
                        .child(
                            div().flex().justify_end().child(
                                Button::new("save-compose-command")
                                    .loading(self.pending)
                                    .on_click(cx.listener(|this, _, _, cx| this.submit(cx)))
                                    .child("Save"),
                            ),
                        ),
                ),
            )
    }
}
