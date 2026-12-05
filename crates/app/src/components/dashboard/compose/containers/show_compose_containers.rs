//! ≈ `components/dashboard/compose/containers/show-compose-containers.tsx`: táboa cos
//! contedores do compose e as súas accións (logs, config, mounts, networks, restart,
//! start, stop, kill).

use dokploy_api::routers::docker;
use dokploy_api::schema::application::AppContainer;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button as KitButton, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::docker::logs::docker_logs_id::DockerLogsId;
use crate::components::dashboard::docker::terminal::docker_terminal_modal;
use crate::components::shared::json_dialog;
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::table::{self, Column};
use crate::components::ui::{card, sonner};
use crate::globals::color;
use crate::utils::api;

pub struct ShowComposeContainers {
    app_name: String,
    /// `"stack" | "docker-compose"`
    app_type: &'static str,
    server_id: Option<String>,
    service_id: Option<String>,
    data: Option<Vec<AppContainer>>,
    pending: bool,
    /// Contedor cunha acción en curso (`actionLoading`).
    action_loading: Option<String>,
}

impl ShowComposeContainers {
    pub fn new(
        app_name: String,
        app_type: &'static str,
        server_id: Option<String>,
        service_id: Option<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self {
            app_name,
            app_type,
            server_id: server_id.filter(|s| !s.is_empty()),
            service_id,
            data: None,
            pending: false,
            action_loading: None,
        };
        this.load(cx);
        this
    }

    /// `docker.getContainersByAppNameMatch({ appName, appType, serverId })` (`enabled: !!appName`).
    fn load(&mut self, cx: &mut Context<Self>) {
        if self.app_name.is_empty() {
            return;
        }
        self.pending = true;
        cx.notify();
        let (app_name, app_type, server_id) = (self.app_name.clone(), self.app_type, self.server_id.clone());
        let request = api::call(cx, move |c| async move {
            docker::get_compose_containers(&c, &app_name, app_type, server_id.as_deref()).await
        });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.pending = false;
                if let Ok(list) = result {
                    this.data = Some(list);
                } else if this.data.is_none() {
                    this.data = Some(Vec::new());
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `handleAction(action, mutation)`
    fn action(&mut self, action: &'static str, container_id: String, cx: &mut Context<Self>) {
        if self.action_loading.is_some() {
            return;
        }
        self.action_loading = Some(container_id.clone());
        cx.notify();
        let server_id = self.server_id.clone();
        let request = api::call(cx, move |c| async move {
            let (id, server) = (container_id.as_str(), server_id.as_deref());
            match action {
                "restart" => docker::restart_container(&c, id, server).await,
                "start" => docker::start_container(&c, id, server).await,
                "stop" => docker::stop_container(&c, id, server).await,
                _ => docker::kill_container(&c, id, server).await,
            }
        });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.action_loading = None;
                match result {
                    Ok(()) => {
                        sonner::success(format!("Container {action} successfully"), None, cx);
                        this.load(cx);
                    }
                    Err(err) => {
                        sonner::error(format!("Failed to {action} container: {err:#}"), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn columns(&self) -> Vec<Column> {
        let mut columns = vec![Column::flex(1.4), Column::fixed(130.), Column::flex(1.2)];
        if self.app_type == "stack" {
            columns.push(Column::flex(0.8));
        }
        columns.push(Column::fixed(150.));
        columns.push(Column::fixed(72.).right());
        columns
    }

    fn actions_menu(&self, container: &AppContainer, i: usize, cx: &mut Context<Self>) -> AnyElement {
        if container.container_id.is_empty() {
            return div().into_any_element();
        }
        if self.action_loading.as_deref() == Some(container.container_id.as_str()) {
            return icon(Lucide::LoaderCircle).text_color(color::muted_foreground()).into_any_element();
        }
        let busy = self.action_loading.is_some();
        let (id, name) = (container.container_id.clone(), container.name.clone());
        let (server, service) = (self.server_id.clone(), self.service_id.clone());
        let this = cx.entity().downgrade();
        KitButton::new(("compose-container-actions", i))
            .ghost()
            .icon(Lucide::Ellipsis)
            .dropdown_menu(move |menu, _, _| {
                let config = |title: &'static str, description: &'static str, pointer: &'static str| {
                    let (id, server) = (id.clone(), server.clone());
                    PopupMenuItem::new(match title {
                        "Container Config" => "View Config",
                        "Container Mounts" => "View Mounts",
                        _ => "View Networks",
                    })
                    .on_click(move |_, window, cx| {
                        let (id, server) = (id.clone(), server.clone());
                        let load = api::call(cx, move |c| async move { docker::get_config(&c, &id, server.as_deref()).await });
                        let load = async move {
                            load.await.map(|v| if pointer.is_empty() { v } else { v.pointer(pointer).cloned().unwrap_or_default() })
                        };
                        json_dialog::open(window, cx, title, description, load);
                    })
                };
                let action = |label: &'static str, action: &'static str| {
                    let (id, this) = (id.clone(), this.clone());
                    PopupMenuItem::new(label)
                        .disabled(busy)
                        .on_click(move |_, _, cx| {
                            let id = id.clone();
                            this.update(cx, |this, cx| this.action(action, id, cx)).ok();
                        })
                };
                let (logs_id, logs_name, logs_server, logs_service) = (id.clone(), name.clone(), server.clone(), service.clone());
                let (term_id, term_server, term_service) = (id.clone(), server.clone(), service.clone());
                menu.label("Actions")
                    .item(PopupMenuItem::new("View Logs").on_click(move |_, window, cx| {
                        open_logs(
                            logs_id.clone(),
                            logs_name.clone(),
                            logs_server.clone(),
                            logs_service.clone(),
                            window,
                            cx,
                        )
                    }))
                    .item(config("Container Config", "See in detail the config of this container", ""))
                    .item(config("Container Mounts", "Volumes and bind mounts of this container", "/Mounts"))
                    .item(config(
                        "Container Networks",
                        "Networks this container is attached to",
                        "/NetworkSettings/Networks",
                    ))
                    .item(PopupMenuItem::new("Terminal").on_click(move |_, window, cx| {
                        docker_terminal_modal::open(
                            term_id.clone(),
                            term_server.clone(),
                            term_service.clone(),
                            window,
                            cx,
                        )
                    }))
                    .separator()
                    .item(action("Restart", "restart"))
                    .item(action("Start", "start"))
                    .item(action("Stop", "stop"))
                    .item(action("Kill", "kill"))
            })
            .into_any_element()
    }
}

/// Diálogo "View Logs" (`DockerLogsId` co `runType="native"`).
fn open_logs(
    container_id: String,
    name: String,
    server_id: Option<String>,
    service_id: Option<String>,
    window: &mut Window,
    cx: &mut App,
) {
    let logs = cx.new(|cx| {
        let mut logs = DockerLogsId::new(server_id, "native", service_id, window, cx);
        logs.set_container(Some(container_id), "native", cx);
        logs
    });
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(1280.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("View Logs"))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child(format!("Logs for {name}")),
                    ),
            )
            .child(div().flex().flex_col().gap_4().pt_2p5().child(logs.clone()))
    });
}

/// `variant` do `Badge` do estado.
fn state_badge(state: &str) -> Div {
    let variant = match state {
        "running" => BadgeVariant::Default,
        "exited" | "pending" | "preparing" | "starting" | "ready" => BadgeVariant::Secondary,
        _ => BadgeVariant::Destructive,
    };
    badge(variant, state.to_string())
}

impl Render for ShowComposeContainers {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let loading = self.data.is_none();
        let stack = self.app_type == "stack";
        let columns = self.columns();

        let content = match self.data.clone() {
            None => div()
                .flex()
                .h(px(180.))
                .items_center()
                .justify_center()
                .child(icon(Lucide::LoaderCircle).size_6().text_color(color::muted_foreground())),
            Some(list) if list.is_empty() => div()
                .flex()
                .h(px(180.))
                .items_center()
                .justify_center()
                .text_color(color::muted_foreground())
                .child("No containers found. Deploy the compose to see containers here."),
            Some(list) => {
                let mut head: Vec<AnyElement> = ["Name", "State", "Status"]
                    .into_iter()
                    .map(|h| div().child(h).into_any_element())
                    .collect();
                if stack {
                    head.push(div().child("Node").into_any_element());
                }
                head.push(div().child("Container ID").into_any_element());
                head.push(div().into_any_element());
                let len = list.len();
                let rows = list
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        let mut cells: Vec<AnyElement> = vec![
                            div().font_weight(FontWeight::MEDIUM).truncate().child(c.name.clone()).into_any_element(),
                            state_badge(&c.state).into_any_element(),
                            div().truncate().child(c.status.clone().unwrap_or_default()).into_any_element(),
                        ];
                        if stack {
                            cells.push(
                                div()
                                    .truncate()
                                    .child(c.node.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| "-".into()))
                                    .into_any_element(),
                            );
                        }
                        cells.push(
                            div()
                                .truncate()
                                .font_family("monospace")
                                .text_sm()
                                .text_color(color::muted_foreground())
                                .child(if c.container_id.is_empty() { "-".to_string() } else { c.container_id.clone() })
                                .into_any_element(),
                        );
                        cells.push(self.actions_menu(c, i, cx));
                        table::column_row(("compose-container", i), &columns, cells, i + 1 == len).into_any_element()
                    })
                    .collect::<Vec<_>>();
                table::table().child(table::column_header(&columns, head)).children(rows)
            }
        };

        card::card()
            .bg(color::background())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .p_6()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(div().text_xl().font_weight(FontWeight::MEDIUM).child("Containers"))
                            .child(card::description(
                                "Inspect each container in this compose and run basic lifecycle actions.",
                            )),
                    )
                    .child(
                        Button::new("refresh-compose-containers")
                            .variant(Variant::Outline)
                            .size(Size::Icon)
                            .disabled(self.pending)
                            .on_click(cx.listener(|this, _, _, cx| this.load(cx)))
                            .when(loading || self.pending, |b| b.child(icon(Lucide::LoaderCircle)))
                            .when(!(loading || self.pending), |b| b.child(icon(Lucide::RefreshCw))),
                    ),
            )
            .child(card::card_content().child(content))
    }
}
