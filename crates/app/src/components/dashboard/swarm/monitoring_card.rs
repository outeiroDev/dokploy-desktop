//! ≈ `components/dashboard/swarm/monitoring-card.tsx` + `details/details-card.tsx`
//! (`SwarmMonitorCard` e `NodeCard`).
//!
//! Pendente: `ShowNodeApplications` (diálogo coas aplicacións do nodo).

use dokploy_api::routers::swarm;
use dokploy_api::schema::docker::SwarmNode;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::Value;

use crate::components::shared::json_dialog;
use crate::components::ui::badge::{Variant as Badge, badge};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::dashboard::docker::ui::card;
use crate::globals::{color, radius};
use crate::router::{self, Route};
use crate::utils::api;

fn emerald_600() -> Hsla {
    rgb(0x009966).into()
}

pub struct SwarmMonitorCard {
    server_id: Option<String>,
    /// `None` cargando; `Some(Err)` = "Failed to load data".
    nodes: Option<Result<Vec<SwarmNode>, ()>>,
    /// `swarm.getNodeInfo` por nodo (índice en `nodes`).
    info: Vec<Option<Value>>,
}

impl SwarmMonitorCard {
    pub fn new(server_id: Option<String>, cx: &mut Context<Self>) -> Self {
        let server = server_id.clone();
        let request = api::call(cx, move |c| async move { swarm::get_nodes(&c, server.as_deref()).await });
        cx.spawn(async move |this, cx| {
            let result = request.await.map_err(drop);
            let ids: Vec<String> = result.iter().flatten().map(|n| n.id.clone()).collect();
            let server = this
                .update(cx, |this, cx| {
                    this.info = vec![None; ids.len()];
                    this.nodes = Some(result);
                    cx.notify();
                    this.server_id.clone()
                })
                .ok()
                .flatten();
            for (i, id) in ids.into_iter().enumerate() {
                let server = server.clone();
                let Ok(request) = this.update(cx, |_, cx| {
                    api::call(cx, move |c| async move { swarm::get_node_info(&c, &id, server.as_deref()).await })
                }) else {
                    return;
                };
                let info = request.await.ok();
                this.update(cx, |this, cx| {
                    if let Some(slot) = this.info.get_mut(i) {
                        *slot = info;
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
        Self {
            server_id,
            nodes: None,
            info: Vec::new(),
        }
    }
}

/// Tarxeta de estatística: título + icona en caixa verde e o valor.
fn stat_card(title: &'static str, online: bool, lucide: Lucide, value: String) -> Div {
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
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(title))
                        .when(online, |el| el.child(badge(Badge::Green, "Online"))),
                )
                .child(
                    div()
                        .p_2()
                        .rounded(radius::md())
                        .bg(color::alpha(emerald_600(), 0.2))
                        .child(icon(lucide).text_color(emerald_600())),
                ),
        )
        .child(div().px_6().pb_6().text_2xl().font_weight(FontWeight::BOLD).child(value))
}

fn node_card(node: &SwarmNode, info: Option<&Value>, server_id: Option<String>, i: usize) -> Div {
    let role = if node.manager_status.is_empty() { "Worker".to_string() } else { node.manager_status.clone() };
    let Some(info) = info else {
        return card::card()
            .bg(color::background())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .p_6()
                    .text_lg()
                    .font_weight(FontWeight::MEDIUM)
                    .child(node.hostname.clone())
                    .child(badge(Badge::Green, role)),
            )
            .child(
                div()
                    .flex()
                    .justify_center()
                    .px_6()
                    .pb_6()
                    .child(icon(Lucide::LoaderCircle).size_6().text_color(color::muted_foreground())),
            );
    };
    let resources = &info["Description"]["Resources"];
    let cpu = resources["NanoCPUs"].as_f64().map_or("-".into(), |n| format!("{:.2}", n / 1e9));
    let mem = resources["MemoryBytes"]
        .as_f64()
        .map_or("-".into(), |n| format!("{:.2}", n / 1024f64.powi(3)));
    let addr = info["Status"]["Addr"].as_str().unwrap_or("").to_string();
    let metric = |lucide: Lucide, label: &'static str, value: String| {
        div()
            .flex()
            .flex_1()
            .flex_col()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .text_sm()
                    .text_color(color::muted_foreground())
                    .child(icon(lucide).mr_2())
                    .child(label),
            )
            .child(value)
    };
    let (node_id, server) = (node.id.clone(), server_id);
    card::card()
        .bg(color::background())
        .child(div().p_6().text_lg().font_weight(FontWeight::MEDIUM).child("Node Status"))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_6()
                .px_6()
                .pb_6()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_y_2()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_4()
                                .p_2()
                                .rounded(radius::xl())
                                .border_1()
                                .border_color(color::border())
                                .child(div().size(px(10.)).rounded_full().bg(if node.status == "Ready" {
                                    rgb(0x00c950).into()
                                } else {
                                    color::red_500()
                                }))
                                .child(div().font_weight(FontWeight::MEDIUM).child(node.hostname.clone()))
                                .child(badge(Badge::Green, role)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_4()
                                .child(badge(Badge::Green, format!("TLS Status: {}", node.tls_status)))
                                .child(badge(Badge::Blue, format!("Availability: {}", node.availability))),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap_4()
                        .child(metric(Lucide::HardDrive, "Engine Version", node.engine_version.clone()))
                        .child(metric(Lucide::Cpu, "CPU", format!("{cpu} Core(s)")))
                        .child(metric(Lucide::Database, "Memory", format!("{mem} GB")))
                        .child(metric(Lucide::Box, "IP Address", addr)),
                )
                .child(
                    div().flex().justify_end().w_full().gap_4().child(
                        Button::new(("node-config", i))
                            .variant(Variant::Outline)
                            .on_click(move |_, window, cx| {
                                let (id, s) = (node_id.clone(), server.clone());
                                let load = api::call(cx, move |c| async move { swarm::get_node_info(&c, &id, s.as_deref()).await });
                                json_dialog::open(window, cx, "Node Config", "See in detail the metadata of this node", load);
                            })
                            .child("View Config"),
                    ),
                ),
        )
}

impl Render for SwarmMonitorCard {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(card::title(Lucide::Workflow, "Docker Swarm Overview"))
                    .child(card::description("Monitor and manage your Docker Swarm cluster")),
            )
            .when(self.server_id.is_none(), |el| {
                el.child(
                    Button::new("manage-cluster")
                        .on_click(|_, window, cx| {
                            router::navigate(
                                Route::Docker {
                                    tab: Some("swarm".into()),
                                    subtab: Some("nodes".into()),
                                    server_id: None,
                                },
                                window,
                                cx,
                            )
                        })
                        .child(icon(Lucide::Settings).mr_2())
                        .child("Manage Cluster"),
                )
            });

        let body = match &self.nodes {
            None => card::loading(px(400.)).into_any_element(),
            Some(Err(())) => div()
                .flex()
                .items_center()
                .justify_center()
                .min_h(px(400.))
                .text_color(color::destructive())
                .child("Failed to load data")
                .into_any_element(),
            Some(Ok(nodes)) => {
                let total = nodes.len();
                let active = nodes.iter().filter(|n| n.status == "Ready").count();
                let managers = nodes
                    .iter()
                    .filter(|n| n.manager_status == "Leader" || n.manager_status == "Reachable")
                    .count();
                let width = f32::from(window.viewport_size().width);
                // `xl:grid-cols-2 2xl:grid-cols-3`
                let cols = if width >= 1536. { 3 } else if width >= 1280. { 2 } else { 1 };
                let cards: Vec<Div> = nodes
                    .iter()
                    .enumerate()
                    .map(|(i, n)| node_card(n, self.info.get(i).and_then(Option::as_ref), self.server_id.clone(), i))
                    .collect();
                let mut grid = div().flex().flex_col().gap_4();
                let mut it = cards.into_iter().peekable();
                while it.peek().is_some() {
                    let mut row: Vec<AnyElement> = it.by_ref().take(cols).map(|c| div().flex_1().min_w_0().child(c).into_any_element()).collect();
                    while row.len() < cols {
                        row.push(div().flex_1().into_any_element());
                    }
                    grid = grid.child(div().flex().gap_4().children(row));
                }
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .gap_6()
                            .child(stat_card("Total Nodes", false, Lucide::Server, total.to_string()))
                            .child(stat_card("Active Nodes", true, Lucide::Activity, format!("{active} / {total}")))
                            .child(stat_card("Manager Nodes", true, Lucide::Monitor, format!("{managers} / {total}"))),
                    )
                    .child(grid)
                    .into_any_element()
            }
        };

        card::outer().child(card::inner().p_6().gap_4().child(header).child(body))
    }
}
