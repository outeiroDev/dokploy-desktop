//! ≈ `security/exposed-ports-tab.tsx`: portos escoitando nunha interface pública e UFW.

use dokploy_api::routers::server_security;
use dokploy_api::schema::server_security::ExposedPorts;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Query;
use super::section_header::{error_state, loading_state, section_header};
use crate::components::dashboard::settings::servers::ui::{bordered, fetch};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::table::{self, Column};
use crate::globals::color;

const COLUMNS: [Column; 5] = [
    Column::flex(0.8),
    Column::flex(1.4),
    Column::flex(1.2),
    Column::flex(1.4),
    Column::flex(0.8),
];

/// `RISK_BADGES`
fn risk_badge(risk: &str) -> Div {
    match risk {
        "critical" => badge(BadgeVariant::Red, "Critical"),
        "high" => badge(BadgeVariant::Orange, "High"),
        "medium" => badge(BadgeVariant::Yellow, "Review"),
        _ => badge(BadgeVariant::Blank, "Expected"),
    }
}

pub struct ExposedPortsTab {
    server_id: String,
    query: Query<ExposedPorts>,
}

impl ExposedPortsTab {
    pub fn new(server_id: String, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            server_id,
            query: Query::default(),
        };
        this.refetch(cx);
        this
    }

    fn refetch(&mut self, cx: &mut Context<Self>) {
        self.query.refetching = self.query.data.is_some() || self.query.error.is_some();
        let id = self.server_id.clone();
        fetch(cx, move |c| async move { server_security::exposed_ports(&c, &id).await }, |this: &mut Self, r, _| {
            this.query.set(r)
        });
    }
}

impl Render for ExposedPortsTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let refetching = self.query.refetching;
        if let Some(err) = self.query.error.clone() {
            return error_state(err, refetching, cx.listener(|this, _, _, cx| {
                this.refetch(cx);
                cx.notify();
            }))
            .into_any_element();
        }
        let Some(data) = self.query.data.clone() else {
            return loading_state("Scanning listening ports...").into_any_element();
        };
        let ports = data.ports;
        let ufw = data.ufw.unwrap_or_default();
        let risky = ports.iter().filter(|p| p.risk == "critical" || p.risk == "high").count();
        let has_docker = ports.iter().any(|p| p.docker_name.is_some());

        let firewall = bordered()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .text_sm()
            .child(div().font_weight(FontWeight::MEDIUM).child("Firewall (UFW)"))
            .when(!ufw.installed, |el| el.child(badge(BadgeVariant::Blank, "Not installed")))
            .when(ufw.installed, |el| {
                el.child(badge(
                    if ufw.active { BadgeVariant::Green } else { BadgeVariant::Red },
                    if ufw.active { "Active" } else { "Inactive" },
                ))
                .when_some(ufw.default_incoming.clone().filter(|_| ufw.active), |el, d| {
                    el.child(
                        div()
                            .flex()
                            .gap_1()
                            .text_color(color::muted_foreground())
                            .child("Default incoming:")
                            .child(div().font_weight(FontWeight::MEDIUM).text_color(color::foreground()).child(d)),
                    )
                })
            });

        let header = table::column_header(
            &COLUMNS,
            ["Port", "Service", "Process", "Listening on", "Risk"]
                .into_iter()
                .map(|h| h.into_any_element())
                .collect(),
        );
        let rows: Vec<AnyElement> = if ports.is_empty() {
            vec![
                table::full_row(div().text_center().text_color(color::muted_foreground()).child("No public ports found"))
                    .into_any_element(),
            ]
        } else {
            let n = ports.len();
            ports
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    table::column_row(
                        ("port-row", i),
                        &COLUMNS,
                        vec![
                            div()
                                .font_family("monospace")
                                .child(format!("{}/{}", p.port, p.protocol))
                                .into_any_element(),
                            div().child(p.label.clone().unwrap_or_else(|| "Unknown".into())).into_any_element(),
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    p.docker_name
                                        .clone()
                                        .or_else(|| p.process.clone())
                                        .unwrap_or_else(|| "-".into()),
                                )
                                .when(p.docker_name.is_some(), |el| {
                                    el.child(div().text_xs().text_color(color::muted_foreground()).child("Docker"))
                                })
                                .into_any_element(),
                            div()
                                .font_family("monospace")
                                .text_xs()
                                .whitespace_normal()
                                .child(p.addresses.join(", "))
                                .into_any_element(),
                            risk_badge(&p.risk).into_any_element(),
                        ],
                        i + 1 == n,
                    )
                    .into_any_element()
                })
                .collect()
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(section_header(
                "ports-refresh",
                "Exposed Ports",
                "Ports listening on a public interface of this server.",
                refetching,
                cx.listener(|this, _, _, cx| {
                    this.refetch(cx);
                    cx.notify();
                }),
            ))
            .child(firewall)
            .when(risky > 0, |el| {
                el.child(alert_block(
                    AlertType::Error,
                    format!(
                        "{risky} sensitive {} reachable from outside. Unless they are meant to be public, stop publishing them or restrict access with a firewall at your cloud provider.",
                        if risky == 1 { "port is" } else { "ports are" }
                    ),
                ))
            })
            .when(has_docker, |el| {
                el.child(alert_block(
                    AlertType::Warning,
                    "Ports published by Docker bypass UFW rules: blocking them in UFW does not make them private.",
                ))
            })
            .child(table::table().rounded_lg().child(header).children(rows))
            .into_any_element()
    }
}
