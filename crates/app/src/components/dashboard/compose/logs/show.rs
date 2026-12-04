//! ≈ `components/dashboard/compose/logs/show.tsx` (`ShowDockerLogsCompose`) e, co
//! interruptor Native/Swarm, `show-stack.tsx` (`ShowDockerLogsStack`): tarxeta "Logs" co
//! selector de contedor (refrescado cada 5 s) e `DockerLogsId`.

use std::time::Duration;

use dokploy_api::routers::docker;
use dokploy_api::schema::application::AppContainer;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::form;
use crate::components::dashboard::docker::logs::docker_logs_id::{DockerLogsId, PLACEHOLDER_CONTAINER_ID};
use crate::components::dashboard::docker::logs::utils::resolve_container_selection;
use crate::components::ui::select::{Select, SelectEvent};
use crate::components::ui::{card, switch};
use crate::globals::{color, radius};
use crate::utils::api;

/// Texto de cada opción (o `Select` só pinta texto; o estado vai no lugar do `Badge`).
fn option_label(container: &AppContainer, swarm: bool) -> String {
    if swarm {
        format!(
            "{} ({}@{}) {}{}",
            container.name,
            container.container_id,
            container.node.clone().unwrap_or_default(),
            container.state,
            container.current_state.as_ref().map(|s| format!(" {s}")).unwrap_or_default()
        )
    } else {
        format!(
            "{} ({}) {}{}",
            container.name,
            container.container_id,
            container.state,
            container.status.as_ref().filter(|s| !s.is_empty()).map(|s| format!(" {s}")).unwrap_or_default()
        )
    }
}

pub struct ShowDockerLogsCompose {
    app_name: String,
    /// `"docker-compose"` ou `"stack"` (este último co interruptor Native/Swarm).
    app_type: &'static str,
    server_id: Option<String>,
    /// Só stack: `option === "native"`.
    native: bool,
    containers: Option<Vec<AppContainer>>,
    select: Entity<Select>,
    logs: Entity<DockerLogsId>,
    _sub: Subscription,
    _poll: Task<()>,
}

impl ShowDockerLogsCompose {
    pub fn new(
        app_name: String,
        app_type: &'static str,
        server_id: Option<String>,
        service_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let server_id = server_id.filter(|s| !s.is_empty());
        let select = cx.new(|_| Select::new("", 960.).placeholder("Select a container"));
        let logs = cx.new(|cx| DockerLogsId::new(server_id.clone(), "native", service_id, window, cx));
        let sub = cx.subscribe(&select, |this, select, _: &SelectEvent, cx| {
            let id = select.read(cx).value().to_string();
            let run_type = this.run_type();
            this.logs.update(cx, |l, cx| l.set_container(Some(id), run_type, cx));
            cx.notify();
        });
        // `refetchInterval: 5000`
        let poll = cx.spawn(async move |this, cx| {
            loop {
                if this.update(cx, |this, cx| this.load(cx)).is_err() {
                    break;
                }
                cx.background_executor().timer(Duration::from_secs(5)).await;
            }
        });
        Self {
            app_name,
            app_type,
            server_id,
            native: true,
            containers: None,
            select,
            logs,
            _sub: sub,
            _poll: poll,
        }
    }

    fn is_stack(&self) -> bool {
        self.app_type == "stack"
    }

    fn run_type(&self) -> &'static str {
        if self.native { "native" } else { "swarm" }
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        if self.app_name.is_empty() {
            return;
        }
        let (app_name, app_type, server_id, native) =
            (self.app_name.clone(), self.app_type, self.server_id.clone(), self.native);
        let request = api::call(cx, move |c| async move {
            if native {
                docker::get_compose_containers(&c, &app_name, app_type, server_id.as_deref()).await
            } else {
                docker::get_stack_containers_by_app_name(&c, &app_name, server_id.as_deref()).await
            }
        });
        cx.spawn(async move |this, cx| {
            let Ok(mut list) = request.await else { return };
            this.update(cx, |this, cx| {
                // Cambiou o modo mentres se pedía: descártase.
                if this.native != native {
                    return;
                }
                if this.is_stack() && native {
                    // `data?.filter((container) => container.containerId)`
                    list.retain(|c| !c.container_id.is_empty());
                }
                let swarm = !this.native;
                let options: Vec<(String, String)> =
                    list.iter().map(|c| (c.container_id.clone(), option_label(c, swarm))).collect();
                let ids: Vec<String> = list.iter().map(|c| c.container_id.clone()).collect();
                let current = this.select.read(cx).value().to_string();
                let selected = resolve_container_selection(
                    Some(current.as_str()).filter(|c| !c.is_empty()),
                    Some(&ids),
                );
                let unchanged = this.containers.as_ref().is_some_and(|old| {
                    old.len() == list.len()
                        && old.iter().zip(&list).all(|(a, b)| option_label(a, swarm) == option_label(b, swarm))
                });
                if !unchanged || selected.as_deref() != Some(current.as_str()) {
                    this.select.update(cx, |s, cx| {
                        *s = Select::new(selected.clone().unwrap_or_default(), 960.)
                            .placeholder("Select a container")
                            .options(options);
                        cx.notify();
                    });
                }
                let run_type = this.run_type();
                this.logs.update(cx, |l, cx| {
                    l.set_container(Some(selected.unwrap_or_else(|| PLACEHOLDER_CONTAINER_ID.into())), run_type, cx)
                });
                this.containers = Some(list);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `onCheckedChange`: borra a selección e cambia de modo.
    fn toggle_native(&mut self, cx: &mut Context<Self>) {
        self.native = !self.native;
        let run_type = self.run_type();
        self.logs.update(cx, |l, cx| l.set_container(None, run_type, cx));
        self.select.update(cx, |s, cx| {
            *s = Select::new("", 960.).placeholder("Select a container");
            cx.notify();
        });
        self.containers = None;
        self.load(cx);
        cx.notify();
    }
}

impl Render for ShowDockerLogsCompose {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let loading = self.containers.is_none();
        let selected = self.select.read(cx).value().to_string();
        let error = (self.is_stack() && !self.native)
            .then(|| {
                self.containers
                    .iter()
                    .flatten()
                    .find(|c| c.container_id == selected)
                    .and_then(|c| c.error.clone())
                    .filter(|e| !e.is_empty())
            })
            .flatten();
        let count = self.containers.as_ref().map_or(0, Vec::len);
        let label = || form::label("Select a container to view logs");

        card::card()
            .bg(color::background())
            .child(
                card::card_header()
                    .child(div().text_xl().font_weight(FontWeight::MEDIUM).child("Logs"))
                    .child(card::description("Watch the logs of the application in real time")),
            )
            .child(
                card::card_content()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .when(!self.is_stack(), |el| el.child(label()))
                    .when(self.is_stack(), |el| {
                        el.child(
                            div()
                                .flex()
                                .justify_between()
                                .items_center()
                                .gap_2()
                                .child(label())
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(color::muted_foreground())
                                                .child(if self.native { "Native" } else { "Swarm" }),
                                        )
                                        .child(switch::switch(
                                            "compose-logs-native",
                                            self.native,
                                            false,
                                            cx.listener(|this, _, _, cx| this.toggle_native(cx)),
                                        )),
                                ),
                        )
                    })
                    .when(loading, |el| {
                        el.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .h_10()
                                .px_3()
                                .rounded(radius::lg())
                                .border_1()
                                .border_color(color::input())
                                .text_sm()
                                .text_color(color::muted_foreground())
                                .child("Loading..."),
                        )
                    })
                    .when(!loading, |el| {
                        el.child(self.select.clone()).child(
                            div()
                                .text_xs()
                                .text_color(color::muted_foreground())
                                .child(format!("Containers ({count})")),
                        )
                    })
                    .when_some(error, |el, e| {
                        el.child(
                            div()
                                .flex()
                                .gap_1()
                                .rounded(radius::md())
                                .bg(color::alpha(color::destructive(), 0.1))
                                .border_1()
                                .border_color(color::alpha(color::destructive(), 0.2))
                                .px_3()
                                .py_2()
                                .text_sm()
                                .text_color(color::destructive())
                                .child(div().font_weight(FontWeight::MEDIUM).child("Error: "))
                                .child(e),
                        )
                    })
                    .child(self.logs.clone()),
            )
    }
}
