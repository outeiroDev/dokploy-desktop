//! ≈ `components/dashboard/postgres/advanced/show-custom-command.tsx`: imaxe de Docker,
//! comando e argumentos de calquera base de datos (a pesar da carpeta, úsano as seis).

use dokploy_api::schema::{Database, ServiceKind};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Map, Value};

use crate::components::dashboard::shared::database::{self, DatabaseStore};
use crate::components::dashboard::shared::form;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{self, Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::color;
use crate::utils::api;

/// `getPostgresMountPath(dockerImage)`: dende postgres 18 os datos van en `/var/lib/postgresql/<v>/docker`.
fn postgres_mount_path(image: &str) -> String {
    let version = image
        .split_once("postgres:")
        .map(|(_, rest)| rest.chars().take_while(char::is_ascii_digit).collect::<String>())
        .and_then(|v| v.parse::<u32>().ok());
    match version {
        Some(v) if v >= 18 => format!("/var/lib/postgresql/{v}/docker"),
        _ => "/var/lib/postgresql/data".into(),
    }
}

/// `mountPathWarning`: `(expectedPath, currentPath)` se o volume de datos non casa coa imaxe.
fn mount_path_warning(kind: ServiceKind, image: &str, data: &Database) -> Option<(String, String)> {
    if kind != ServiceKind::Postgres || image.is_empty() {
        return None;
    }
    // `/^\/var\/lib\/postgresql(\/|$)/`
    let data_mounts: Vec<&str> = data
        .mounts
        .iter()
        .filter(|m| m.r#type == "volume")
        .map(|m| m.mount_path.as_str())
        .filter(|p| *p == "/var/lib/postgresql" || p.starts_with("/var/lib/postgresql/"))
        .collect();
    if data_mounts.is_empty() {
        return None;
    }
    let expected = postgres_mount_path(image);
    if data_mounts.contains(&expected.as_str()) {
        return None;
    }
    Some((expected, data_mounts.join(", ")))
}

pub struct ShowCustomCommand {
    store: Entity<DatabaseStore>,
    docker_image: Entity<InputState>,
    command: Entity<InputState>,
    args: Vec<Entity<InputState>>,
    image_error: bool,
    arg_errors: Vec<usize>,
    submitting: bool,
    filled: bool,
    _subs: Vec<Subscription>,
}

impl ShowCustomCommand {
    pub fn new(kind: ServiceKind, id: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = DatabaseStore::get(kind, id, cx);
        let docker_image = cx.new(|cx| InputState::new(window, cx).placeholder("postgres:18"));
        let command = cx.new(|cx| {
            InputState::new(window, cx).placeholder(if kind == ServiceKind::Libsql {
                "sqld --db-path iku.db --http-listen-addr 0.0.0.0:8080 --grpc-listen-addr 0.0.0.0:5001 --admin-listen-addr 0.0.0.0:5000"
            } else {
                "Custom command"
            })
        });
        let subs = vec![
            cx.observe_in(&store, window, |this, _, window, cx| this.fill(window, cx)),
            // `form.watch("dockerImage")` para o aviso do volume.
            cx.subscribe(&docker_image, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        let mut this = Self {
            store,
            docker_image,
            command,
            args: Vec::new(),
            image_error: false,
            arg_errors: Vec::new(),
            submitting: false,
            filled: false,
            _subs: subs,
        };
        this.fill(window, cx);
        this
    }

    /// `form.reset({ dockerImage, command, args })`
    fn fill(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(data) = self.store.read(cx).data.clone() else {
            return;
        };
        cx.notify();
        if self.filled {
            return;
        }
        self.filled = true;
        self.docker_image.update(cx, |s, cx| s.set_value(data.docker_image.clone(), window, cx));
        self.command
            .update(cx, |s, cx| s.set_value(data.command.clone().unwrap_or_default(), window, cx));
        self.args = data
            .args
            .clone()
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .map(|(i, arg)| {
                let state = Self::arg_state(i, window, cx);
                state.update(cx, |s, cx| s.set_value(arg, window, cx));
                state
            })
            .collect();
    }

    fn arg_state(index: usize, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        cx.new(|cx| {
            InputState::new(window, cx).placeholder(if index == 0 { "-c" } else { "redis-server --port 6379" })
        })
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let image = form::value(&self.docker_image, cx);
        let args: Vec<String> = self.args.iter().map(|a| form::value(a, cx)).collect();
        self.image_error = image.is_empty();
        self.arg_errors = args.iter().enumerate().filter(|(_, a)| a.is_empty()).map(|(i, _)| i).collect();
        if self.image_error || !self.arg_errors.is_empty() {
            cx.notify();
            return;
        }
        let command = form::value(&self.command, cx);
        let (kind, id) = {
            let s = self.store.read(cx);
            (s.kind, s.id.clone())
        };
        let mut fields = Map::new();
        fields.insert("dockerImage".into(), Value::String(image));
        fields.insert("command".into(), Value::String(command));
        fields.insert("args".into(), Value::from(args));
        self.submitting = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { database::update(&c, kind, &id, fields).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.submitting = false;
                match result {
                    Ok(()) => {
                        sonner::success("Custom Command Updated", None, cx);
                        this.store.update(cx, |s, cx| s.reload(cx));
                    }
                    Err(_) => {
                        sonner::error("Error updating the custom command", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ShowCustomCommand {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (kind, data) = {
            let s = self.store.read(cx);
            (s.kind, s.data.clone().unwrap_or_default())
        };
        let image = form::value(&self.docker_image, cx);
        let warning = mount_path_warning(kind, &image, &data);

        let args = self.args.iter().enumerate().map(|(index, state)| {
            let error = self.arg_errors.contains(&index).then_some("Argument cannot be empty");
            div().flex().flex_col().gap_2().child(
                div()
                    .flex()
                    .gap_2()
                    .child(form::input(state))
                    .child(
                        Button::new(("remove-arg", index))
                            .variant(Variant::Destructive)
                            .size(Size::Icon)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if index < this.args.len() {
                                    this.args.remove(index);
                                    this.arg_errors.clear();
                                }
                                cx.notify();
                            }))
                            .child(icon::trash_2()),
                    ),
            )
            .when_some(error, |el, e| el.child(form::message(e)))
        });

        let form_el = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(form::item(
                        form::label("Docker Image"),
                        form::input(&self.docker_image),
                        None,
                        self.image_error.then(|| "Docker image is required".into()),
                    ))
                    .when_some(warning, |el, (expected, current)| {
                        el.child(alert_block(
                            AlertType::Warning,
                            format!(
                                "This image expects its data directory under {expected}, but the volume of this database is mounted at {current}. Changing the image does not migrate existing data — Postgres may crash-loop or start with an empty database. Adjust the volume mount path in the Volumes section or keep a compatible image before saving."
                            ),
                        ))
                    }),
            )
            .child(form::item(form::label("Command"), form::input(&self.command), None, None))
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
                                        let state = Self::arg_state(this.args.len(), window, cx);
                                        this.args.push(state);
                                        cx.notify();
                                    }))
                                    .child(icon(Lucide::Plus).mr_1())
                                    .child("Add Argument"),
                            ),
                    )
                    .when(self.args.is_empty(), |el| {
                        el.child(card::description(
                            "No arguments added yet. Click \"Add Argument\" to add one.",
                        ))
                    })
                    .children(args),
            )
            .child(
                div().flex().w_full().justify_end().child(
                    Button::new("save-custom-command")
                        .loading(self.submitting)
                        .on_click(cx.listener(|this, _, _, cx| this.submit(cx)))
                        .child("Save"),
                ),
            );

        div().flex().w_full().flex_col().gap_5().child(
            card::card()
                .bg(color::background())
                .child(card::card_header().child(div().text_xl().font_weight(FontWeight::MEDIUM).child("Advanced Settings")))
                .child(card::card_content().flex().flex_col().gap_4().child(form_el)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::postgres_mount_path;

    #[test]
    fn postgres_18_moves_the_data_directory() {
        assert_eq!(postgres_mount_path("postgres:17"), "/var/lib/postgresql/data");
        assert_eq!(postgres_mount_path("postgres:18-alpine"), "/var/lib/postgresql/18/docker");
        assert_eq!(postgres_mount_path("redis:7"), "/var/lib/postgresql/data");
    }
}
