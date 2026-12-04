//! ≈ `components/dashboard/application/logs/show.tsx`: tarxeta "Logs" co selector de
//! contedor (Native = `docker ps` polo nome, Swarm = tarefas do servizo) e `DockerLogsId`.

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

/// `badgeStateColor(state)` como texto (o `Select` só pinta texto).
fn state_label(container: &AppContainer, swarm: bool) -> String {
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
            container.status.as_ref().map(|s| format!(" {s}")).unwrap_or_default()
        )
    }
}

pub struct ShowDockerLogs {
    app_name: String,
    server_id: Option<String>,
    native: bool,
    containers: Option<Vec<AppContainer>>,
    select: Entity<Select>,
    logs: Entity<DockerLogsId>,
    _sub: Subscription,
}

impl ShowDockerLogs {
    pub fn new(
        app_name: String,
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
            let run_type = if this.native { "native" } else { "swarm" };
            this.logs.update(cx, |l, cx| l.set_container(Some(id), run_type, cx));
            cx.notify();
        });
        let mut this = Self {
            app_name,
            server_id,
            native: true,
            containers: None,
            select,
            logs,
            _sub: sub,
        };
        this.load(cx);
        this
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        self.containers = None;
        if self.app_name.is_empty() {
            return;
        }
        let (app_name, server_id, native) = (self.app_name.clone(), self.server_id.clone(), self.native);
        let request = api::call(cx, move |c| async move {
            if native {
                docker::get_containers_by_app_name_match_core(&c, &app_name, server_id.as_deref()).await
            } else {
                docker::get_service_containers_by_app_name(&c, &app_name, server_id.as_deref()).await
            }
        });
        cx.spawn(async move |this, cx| {
            let list = request.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                let swarm = !this.native;
                let options: Vec<(String, String)> =
                    list.iter().map(|c| (c.container_id.clone(), state_label(c, swarm))).collect();
                let ids: Vec<String> = list.iter().map(|c| c.container_id.clone()).collect();
                let current = this.select.read(cx).value().to_string();
                let selected = resolve_container_selection(Some(&current).filter(|c| !c.is_empty()).map(|s| s.as_str()), Some(&ids));
                this.select.update(cx, |s, cx| {
                    *s = Select::new(selected.clone().unwrap_or_default(), 960.)
                        .placeholder("Select a container")
                        .options(options);
                    cx.notify();
                });
                let run_type = if this.native { "native" } else { "swarm" };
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
}

impl Render for ShowDockerLogs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let loading = self.containers.is_none();
        let selected = self.select.read(cx).value().to_string();
        let error = (!self.native)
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
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .child(form::label("Select a container to view logs"))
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
                                        "logs-native",
                                        self.native,
                                        false,
                                        cx.listener(|this, _, _, cx| {
                                            this.native = !this.native;
                                            let run_type = if this.native { "native" } else { "swarm" };
                                            this.logs.update(cx, |l, cx| l.set_container(None, run_type, cx));
                                            this.select.update(cx, |s, cx| {
                                                *s = Select::new("", 960.).placeholder("Select a container");
                                                cx.notify();
                                            });
                                            this.load(cx);
                                            cx.notify();
                                        }),
                                    )),
                            ),
                    )
                    .when(loading, |el| {
                        el.child(
                            div()
                                .flex()
                                .items_center()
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
