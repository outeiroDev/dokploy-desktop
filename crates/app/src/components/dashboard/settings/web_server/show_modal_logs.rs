//! ≈ `settings/web-server/show-modal-logs.tsx`: diálogo "View Logs" dun servizo do
//! sistema (`dokploy`, `dokploy-traefik`) con selector de contedor e `DockerLogsId`.

use dokploy_api::routers::docker;
use dokploy_api::schema::application::AppContainer;
use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use crate::components::dashboard::docker::logs::docker_logs_id::DockerLogsId;
use crate::components::dashboard::shared::form;
use crate::components::dashboard::shared::select_field::{self, State as SelectState};
use crate::globals::color;
use crate::utils::api;

/// `<ShowModalLogs appName serverId type>`: `kind` é `swarm` (por defecto) ou `standalone`.
pub fn open(app_name: &str, server_id: Option<String>, kind: &'static str, window: &mut Window, cx: &mut App) {
    let app_name = app_name.to_string();
    let description = format!("View the logs for {app_name}");
    let view = cx.new(|cx| ShowModalLogs::new(app_name, server_id, kind, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w(px(1280.))
            .max_w(window.viewport_size().width * 0.95)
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
                            .child(description.clone()),
                    ),
            )
            .child(
                div()
                    .id("modal-logs-scroll")
                    .max_h(window.viewport_size().height * 0.75)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}

pub struct ShowModalLogs {
    /// `docker.getContainersByAppLabel` (`None` = `isPending`).
    containers: Option<Vec<AppContainer>>,
    select: Entity<SelectState>,
    logs: Entity<DockerLogsId>,
    _sub: Subscription,
}

impl ShowModalLogs {
    fn new(
        app_name: String,
        server_id: Option<String>,
        kind: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let select = select_field::state("", Vec::<(String, String)>::new(), window, cx);
        let logs = cx.new(|cx| DockerLogsId::new(server_id.clone(), "native", None, window, cx));
        let sub = cx.subscribe(&select, |this, select, _: &select_field::Event, cx| {
            let id = select_field::value(&select, cx);
            this.logs.update(cx, |l, cx| l.set_container(Some(id), "native", cx));
            cx.notify();
        });
        let request = api::call(cx, move |c| async move {
            docker::get_containers_by_app_label(&c, &app_name, server_id.as_deref(), kind).await
        });
        cx.spawn_in(window, async move |this, cx| {
            let list = request.await.unwrap_or_default();
            this.update_in(cx, |this, window, cx| {
                let options: Vec<(String, String)> = list
                    .iter()
                    .map(|c| (c.container_id.clone(), format!("{} ({}) {}", c.name, c.container_id, c.state)))
                    .collect();
                select_field::set_options(&this.select, options, window, cx);
                // `setContainerId(data[0]?.containerId)`
                if let Some(first) = list.first() {
                    select_field::set_value(&this.select, &first.container_id, window, cx);
                    let id = first.container_id.clone();
                    this.logs.update(cx, |l, cx| l.set_container(Some(id), "native", cx));
                }
                this.containers = Some(list);
                cx.notify();
            })
            .ok();
        })
        .detach();
        Self {
            containers: None,
            select,
            logs,
            _sub: sub,
        }
    }
}

impl Render for ShowModalLogs {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let control = match &self.containers {
            None => div()
                .flex()
                .items_center()
                .justify_center()
                .h_10()
                .px_3()
                .border_1()
                .border_color(color::input())
                .rounded_lg()
                .text_sm()
                .text_color(color::muted_foreground())
                .child("Loading...")
                .into_any_element(),
            Some(_) => select_field::select(&self.select, "Select a container").into_any_element(),
        };
        let count = self.containers.as_ref().map_or(0, Vec::len);
        div()
            .flex()
            .flex_col()
            .gap_4()
            .pt_2p5()
            .child(form::label("Select a container to view logs"))
            .child(control)
            .child(
                div()
                    .text_xs()
                    .text_color(color::muted_foreground())
                    .child(format!("Containers ({count})")),
            )
            .child(self.logs.clone())
    }
}
