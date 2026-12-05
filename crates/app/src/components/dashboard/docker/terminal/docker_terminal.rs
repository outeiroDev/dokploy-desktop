//! ≈ `components/dashboard/docker/terminal/docker-terminal.tsx`: selector da shell
//! (Bash ou /bin/sh) e o terminal do contedor polo WebSocket `/docker-container-terminal`.

use std::rc::Rc;

use dokploy_api::wss::docker_container_terminal::{self, TerminalQuery};
use futures::FutureExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::terminal_view::{Connect, TerminalView};
use crate::components::ui::tabs;
use crate::globals::{color, radius};
use crate::utils::api;

/// O contedor co que se monta o modal antes de escoller un (`PLACEHOLDER_CONTAINER_ID`).
pub const PLACEHOLDER_CONTAINER_ID: &str = "select-a-container";

/// `h-[420px]`
const HEIGHT: f32 = 420.;

pub struct DockerTerminal {
    container_id: Option<String>,
    server_id: Option<String>,
    service_id: Option<String>,
    /// `activeWay`: `bash` ou `sh`.
    active_way: &'static str,
    terminal: Option<Entity<TerminalView>>,
}

impl DockerTerminal {
    pub fn new(
        container_id: Option<String>,
        server_id: Option<String>,
        service_id: Option<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self {
            container_id: None,
            server_id: server_id.filter(|s| !s.is_empty()),
            service_id: service_id.filter(|s| !s.is_empty()),
            active_way: "bash",
            terminal: None,
        };
        this.set_container(container_id, cx);
        this
    }

    fn has_container(&self) -> bool {
        self.container_id.as_deref().is_some_and(|c| !c.is_empty() && c != PLACEHOLDER_CONTAINER_ID)
    }

    /// Cambia de contedor e volve conectar.
    pub fn set_container(&mut self, container_id: Option<String>, cx: &mut Context<Self>) {
        if self.container_id == container_id && (self.terminal.is_some() || !self.has_container()) {
            return;
        }
        self.container_id = container_id;
        self.connect(cx);
    }

    fn set_way(&mut self, way: &'static str, cx: &mut Context<Self>) {
        if self.active_way != way {
            self.active_way = way;
            self.connect(cx);
        }
    }

    /// O `useEffect([containerId, activeWay])`: un terminal novo con outra conexión.
    fn connect(&mut self, cx: &mut Context<Self>) {
        self.terminal = None;
        if self.has_container() {
            let container_id = self.container_id.clone().unwrap_or_default();
            let (shell, server_id, service_id) = (self.active_way, self.server_id.clone(), self.service_id.clone());
            let connect: Connect = Rc::new(move |cols, rows, input, output, cx| {
                let (container_id, server_id, service_id) = (container_id.clone(), server_id.clone(), service_id.clone());
                api::call(cx, move |c| async move {
                    let query = TerminalQuery {
                        container_id: &container_id,
                        shell,
                        cols,
                        rows,
                        server_id: server_id.as_deref(),
                        service_id: service_id.as_deref(),
                    };
                    docker_container_terminal::connect(&c, &query, input, output).await
                })
                .boxed_local()
            });
            self.terminal = Some(cx.new(|cx| TerminalView::new(connect, cx)));
        }
        cx.notify();
    }
}

impl Render for DockerTerminal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_container = self.has_container();
        let container_id = self.container_id.clone().unwrap_or_default();
        let way = self.active_way;
        let trigger = |id: &'static str, label: &'static str, value: &'static str, cx: &mut Context<Self>| {
            tabs::trigger(id, label, way == value, cx.listener(move |this, _, _, cx| this.set_way(value, cx)))
        };
        let bash = trigger("way-bash", "Bash", "bash", cx);
        let sh = trigger("way-sh", "/bin/sh", "sh", cx);

        div()
            .flex()
            .flex_col()
            .gap_4()
            .when(has_container, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .mt_4()
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_1()
                                .text_sm()
                                .child("Select way to connect to")
                                .child(div().font_weight(FontWeight::BOLD).child(container_id)),
                        )
                        .child(tabs::list().w_auto().child(bash).child(sh)),
                )
            })
            .map(|el| match self.terminal.clone().filter(|_| has_container) {
                Some(terminal) => el.child(
                    div()
                        .w_full()
                        .h(px(HEIGHT))
                        .rounded(radius::lg())
                        .p_2()
                        .border_1()
                        .border_color(color::border())
                        .child(terminal),
                ),
                None => el.child(
                    div()
                        .flex()
                        .h(px(HEIGHT))
                        .w_full()
                        .items_center()
                        .justify_center()
                        .rounded(radius::lg())
                        .border_1()
                        .border_dashed()
                        .border_color(color::border())
                        .p_4()
                        .text_center()
                        .text_sm()
                        .text_color(color::muted_foreground())
                        .child(
                            "Select a container above to open a terminal. If none are listed, make sure the service is deployed and running.",
                        ),
                ),
            })
    }
}
