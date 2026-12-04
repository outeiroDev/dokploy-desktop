//! ≈ `components/dashboard/swarm/containers/show-swarm-containers.tsx`
//! (+ `summary-cards`, `node-section`, `container-row`, `empty-states`):
//! contedores dos servizos Swarm agrupados por nodo, con CPU e memoria.

use dokploy_api::routers::swarm;
use dokploy_api::schema::docker::{ContainerStat, SwarmNode, SwarmService, SwarmTask};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::badge::{Variant as Badge, badge};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::dashboard::docker::ui::table::{self, Column, Width};
use crate::components::dashboard::docker::ui::card;
use crate::globals::{color, radius};
use crate::utils::api;

const COLUMNS: [Column; 4] = [
    Column::plain("Container", Width::Flex(2.)),
    Column::plain("State", Width::Flex(1.)),
    Column::plain("CPU", Width::Fixed(110.)).right(),
    Column::plain("Memory", Width::Fixed(200.)).right(),
];

struct Data {
    nodes: Vec<SwarmNode>,
    services: Vec<SwarmService>,
    tasks: Vec<SwarmTask>,
    stats: Vec<ContainerStat>,
}

pub struct ShowSwarmContainers {
    /// `None` cargando; `Some(Err)` co erro.
    data: Option<Result<Data, SharedString>>,
}

impl ShowSwarmContainers {
    pub fn new(server_id: Option<String>, cx: &mut Context<Self>) -> Self {
        let (s1, s2, s3) = (server_id.clone(), server_id.clone(), server_id.clone());
        let nodes = api::call(cx, move |c| async move { swarm::get_nodes(&c, s1.as_deref()).await });
        let services = api::call(cx, move |c| async move { swarm::get_node_apps(&c, s2.as_deref()).await });
        let stats = api::call(cx, move |c| async move { swarm::get_container_stats(&c, s3.as_deref()).await });
        cx.spawn(async move |this, cx| {
            let result = async {
                let nodes = nodes.await?;
                let services = services.await?;
                let names: Vec<String> = services.iter().map(|s| s.name.clone()).collect();
                let tasks = if names.is_empty() {
                    Vec::new()
                } else {
                    let request = this.update(cx, |_, cx| {
                        api::call(cx, move |c| async move { swarm::get_app_infos(&c, &names, server_id.as_deref()).await })
                    })?;
                    request.await?
                };
                let stats = stats.await.unwrap_or_default();
                anyhow::Ok(Data { nodes, services, tasks, stats })
            }
            .await;
            this.update(cx, |this, cx| {
                this.data = Some(result.map_err(|e| format!("{e:#}").into()));
                cx.notify();
            })
            .ok();
        })
        .detach();
        Self { data: None }
    }
}

/// Alerta tipo `<Alert>` cunha icona, título e texto.
fn alert(lucide: Lucide, title: &'static str, text: impl Into<SharedString>, destructive: bool) -> Div {
    let fg = if destructive { color::destructive() } else { color::foreground() };
    div()
        .flex()
        .gap_3()
        .p_4()
        .rounded(radius::lg())
        .border_1()
        .border_color(if destructive { color::alpha(color::destructive(), 0.5) } else { color::border() })
        .child(icon(lucide).text_color(fg))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().font_weight(FontWeight::MEDIUM).text_color(fg).child(title))
                .child(div().text_sm().text_color(color::muted_foreground()).child(text.into())),
        )
}

fn state_badge(state: &str) -> Div {
    let lower = state.to_lowercase();
    let variant = if lower.starts_with("running") {
        Badge::Green
    } else if lower.starts_with("failed") || lower.starts_with("rejected") || lower.starts_with("shutdown") {
        Badge::Red
    } else {
        Badge::Yellow
    };
    badge(variant, state.to_string())
}

impl Render for ShowSwarmContainers {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let data = match &self.data {
            None => return card::loading(px(400.)),
            Some(Err(err)) => {
                return div().child(alert(Lucide::CircleAlert, "Failed to Load Services", err.clone(), true));
            }
            Some(Ok(data)) => data,
        };
        if data.services.is_empty() {
            return div().child(alert(
                Lucide::Info,
                "No Swarm Services Found",
                "This view shows containers deployed as Swarm services. Deploy an application or a Docker Compose stack to see its containers here.",
                false,
            ));
        }

        let running: Vec<&SwarmTask> = data.tasks.iter().filter(|t| t.desired_state == "Running").collect();
        let errors = running.iter().filter(|t| !t.error.is_empty()).count();
        let all_running = running.iter().all(|t| t.current_state.starts_with("Running"));

        let summary = |title: &'static str, value: String, extra: Option<Div>| {
            card::card()
                .flex_1()
                .bg(color::background())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_6()
                        .pt_6()
                        .pb_2()
                        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(title))
                        .children(extra),
                )
                .child(div().px_6().pb_6().text_2xl().font_weight(FontWeight::BOLD).child(value))
        };

        let mut sections = Vec::new();
        for node in &data.nodes {
            let tasks: Vec<&&SwarmTask> = running.iter().filter(|t| t.node == node.hostname).collect();
            let count = tasks.len();
            let rows: Vec<AnyElement> = tasks
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    let prefix = format!("{}.{}", t.name, t.id);
                    let stat = data.stats.iter().find(|s| s.name.starts_with(&prefix));
                    table::row(
                        SharedString::from(format!("task-{}-{i}", node.id)),
                        &COLUMNS,
                        vec![
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .child(div().truncate().font_weight(FontWeight::MEDIUM).child(t.name.clone()))
                                .child(div().truncate().text_xs().text_color(color::muted_foreground()).child(t.image.clone()))
                                .when(!t.error.is_empty(), |el| {
                                    el.child(div().text_xs().text_color(color::destructive()).child(t.error.clone()))
                                })
                                .into_any_element(),
                            state_badge(&t.current_state).into_any_element(),
                            div().child(stat.map_or("-".into(), |s| s.cpu_perc.clone())).into_any_element(),
                            div()
                                .text_right()
                                .child(stat.map_or("-".into(), |s| format!("{} ({})", s.mem_usage, s.mem_perc)))
                                .into_any_element(),
                        ],
                        i + 1 == count,
                    )
                    .into_any_element()
                })
                .collect();
            let body = if rows.is_empty() {
                vec![table::message_row("No Running Containers").into_any_element()]
            } else {
                rows
            };
            sections.push(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(icon(Lucide::Server).text_color(color::muted_foreground()))
                            .child(div().font_weight(FontWeight::MEDIUM).child(node.hostname.clone()))
                            .child(badge(Badge::Outline, if node.manager_status.is_empty() { "Worker".into() } else { node.manager_status.clone() }))
                            .child(div().text_xs().text_color(color::muted_foreground()).child(format!("{count} containers"))),
                    )
                    .child(table::table(table::header(&COLUMNS, |_, _, _| {}), body)),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap_6()
            .when(errors > 0, |el| {
                el.child(alert(
                    Lucide::TriangleAlert,
                    "Container Errors Detected",
                    format!("{errors} container(s) report errors. Check the State column for details."),
                    true,
                ))
            })
            .child(
                div()
                    .flex()
                    .gap_4()
                    .child(summary("Swarm Nodes", data.nodes.len().to_string(), None))
                    .child(summary(
                        "Services",
                        data.services.len().to_string(),
                        all_running.then(|| badge(Badge::Default, "All Running")),
                    )),
            )
            .children(sections)
    }
}
