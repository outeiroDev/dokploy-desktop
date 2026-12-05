//! ≈ `components/dashboard/settings/servers/edit-script.tsx`: "Modify Script" (o script
//! de setup do servidor, `server.command`, ou o de por defecto).

use dokploy_api::routers::server;
use dokploy_api::schema::server::{Server, ServerInput};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::ui;
use crate::components::dashboard::application::form;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::color;
use crate::utils::api;

/// `<Button variant="outline">Modify Script <FileTerminal /></Button>`
pub fn trigger(server_id: String) -> Button {
    Button::new("modify-script")
        .variant(Variant::Outline)
        .on_click(move |_, window, cx| open(server_id.clone(), window, cx))
        .child("Modify Script")
        .child(icon(Lucide::FileTerminal).text_color(color::muted_foreground()))
}

pub fn open(server_id: String, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| EditScript::new(server_id, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(1024.))
            .title(
                ui::dialog_header(
                    "Modify Script",
                    Some("Modify the script which install everything necessary to deploy applications on your server,"),
                )
                .child(alert_block(
                    AlertType::Warning,
                    "We recommend not modifying this script unless you know what you are doing.",
                )),
            )
            .child(view.clone())
    });
}

pub struct EditScript {
    server: Option<Server>,
    default_command: Option<String>,
    command: Entity<EditorState>,
    error: Option<&'static str>,
    pending: bool,
}

impl EditScript {
    fn new(server_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let command = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("bash")
                .line_number(true)
                .placeholder("\nset -e\necho \"Hello world\"\n")
        });
        // `server.one` e `getDefaultCommand`; o `useEffect` repón o editor ao chegar.
        let one = api::call(cx, {
            let id = server_id.clone();
            move |c| async move { server::one(&c, &id).await }
        });
        let default = api::call(cx, move |c| async move { server::get_default_command(&c, &server_id).await });
        cx.spawn_in(window, async move |this, cx| {
            let (server, default) = (one.await.ok(), default.await.ok());
            this.update_in(cx, |this, window, cx| {
                this.server = server;
                this.default_command = default;
                this.reset_from_server(window, cx);
            })
            .ok();
        })
        .detach();
        Self {
            server: None,
            default_command: None,
            command,
            error: None,
            pending: false,
        }
    }

    /// `form.reset({ command: server.command || defaultCommand })`
    fn reset_from_server(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(server) = &self.server else { return };
        let value = if server.command.is_empty() {
            self.default_command.clone().unwrap_or_default()
        } else {
            server.command.clone()
        };
        self.command.update(cx, |s, cx| s.set_value(value, window, cx));
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(server) = &self.server else { return };
        let command = self.command.read(cx).value().to_string();
        if command.is_empty() {
            self.error = Some("Command is required");
            cx.notify();
            return;
        }
        self.error = None;
        self.pending = true;
        let mut input = ServerInput::from_server(server);
        input.command = Some(command);
        let request = api::call(cx, move |c| async move { server::update(&c, &input).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.pending = false;
                match result {
                    Ok(()) => sonner::success("Script modified successfully", None, cx),
                    Err(_) => sonner::error("Error modifying the script", cx),
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
}

impl Render for EditScript {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                form::item()
                    .child(form::label("Command"))
                    .child(
                        Editor::new(&self.command).h(window.viewport_size().height * 0.6),
                    )
                    .when_some(self.error, |el, e| el.child(form::message(e))),
            )
            // `DialogFooter className="flex justify-between w-full"`
            .child(
                div()
                    .flex()
                    .justify_between()
                    .w_full()
                    .child(
                        Button::new("reset-script")
                            .variant(Variant::Secondary)
                            .on_click(cx.listener(|this, _, window, cx| {
                                let value = this.default_command.clone().unwrap_or_default();
                                this.command.update(cx, |s, cx| s.set_value(value, window, cx));
                            }))
                            .child("Reset"),
                    )
                    .child(
                        Button::new("save-script")
                            .loading(self.pending)
                            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
                            .child("Save"),
                    ),
            )
    }
}
