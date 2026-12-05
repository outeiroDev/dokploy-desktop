//! ≈ `security/updates-tab.tsx`: parches de seguridade pendentes (apt) e se fai falta reiniciar.

use chrono::{DateTime, Utc};
use dokploy_api::routers::server_security;
use dokploy_api::schema::server_security::PendingUpdates;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Query;
use super::section_header::{error_state, loading_state, section_header};
use crate::components::dashboard::settings::servers::ui::{bordered, fetch};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::globals::color;
use crate::utils::date::format_distance_to_now;

/// `STALE_PACKAGE_LISTS_MS`: 7 días.
const STALE_PACKAGE_LISTS_MS: i64 = 7 * 24 * 60 * 60 * 1000;

pub struct UpdatesTab {
    server_id: String,
    query: Query<PendingUpdates>,
}

impl UpdatesTab {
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
        fetch(cx, move |c| async move { server_security::pending_updates(&c, &id).await }, |this: &mut Self, r, _| {
            this.query.set(r)
        });
    }
}

fn ago(ms: i64) -> String {
    DateTime::<Utc>::from_timestamp_millis(ms).map(format_distance_to_now).unwrap_or_default()
}

fn code(text: &'static str) -> Div {
    div().font_family("monospace").child(text)
}

impl Render for UpdatesTab {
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
            return loading_state("Checking pending updates...").into_any_element();
        };

        let body = if !data.supported {
            alert_block(AlertType::Info, "Update checks are only supported on Debian and Ubuntu servers.")
        } else if !data.check_succeeded {
            alert_block(
                AlertType::Error,
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .child("Couldn't read the pending updates from apt. Run")
                    .child(code("apt list --upgradable"))
                    .child("on the server to see the error."),
            )
        } else {
            let now = Utc::now().timestamp_millis();
            let stale = data.lists_updated_at.is_none_or(|t| now - t > STALE_PACKAGE_LISTS_MS);
            let freshness = if stale {
                alert_block(
                    AlertType::Warning,
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1()
                        .child(format!(
                            "The package lists {}, so this list may be missing updates. Run",
                            match data.lists_updated_at {
                                Some(t) => format!("were last refreshed {}", ago(t)),
                                None => "have never been refreshed".into(),
                            }
                        ))
                        .child(code("apt update"))
                        .child("on the server to refresh them."),
                )
            } else {
                div()
                    .text_xs()
                    .text_color(color::muted_foreground())
                    .child(format!("Package lists refreshed {}.", ago(data.lists_updated_at.unwrap_or(0))))
            };
            let pending = data.pending_security_updates.clone();
            let reboot_by = data.reboot_required_by.join(", ");
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(freshness)
                .child(
                    div()
                        .grid()
                        .grid_cols(2)
                        .gap_4()
                        .child(
                            bordered()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child("Pending security updates"),
                                        )
                                        .child(badge(
                                            if pending.is_empty() { BadgeVariant::Green } else { BadgeVariant::Yellow },
                                            pending.len().to_string(),
                                        )),
                                )
                                .when(pending.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .mt_2()
                                            .text_sm()
                                            .text_color(color::muted_foreground())
                                            .child("The server is up to date."),
                                    )
                                })
                                .when(!pending.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .id("pending-updates")
                                            .mt_3()
                                            .flex()
                                            .flex_wrap()
                                            .gap_1p5()
                                            .max_h(px(160.))
                                            .overflow_y_scroll()
                                            .children(pending.iter().map(|pkg| {
                                                badge(BadgeVariant::Blank, pkg.clone()).font_family("monospace")
                                            })),
                                    )
                                }),
                        )
                        .child(
                            bordered()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Reboot required"))
                                        .child(badge(
                                            if data.reboot_required { BadgeVariant::Orange } else { BadgeVariant::Green },
                                            if data.reboot_required { "Yes" } else { "No" },
                                        )),
                                )
                                .child(div().mt_2().text_sm().text_color(color::muted_foreground()).child(
                                    if data.reboot_required {
                                        format!(
                                            "Updates to {} take effect after a reboot.",
                                            if reboot_by.is_empty() { "system packages".to_string() } else { reboot_by }
                                        )
                                    } else {
                                        "No reboot is needed.".to_string()
                                    },
                                )),
                        ),
                )
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(section_header(
                "updates-refresh",
                "Updates",
                "Operating system security patches available for this server.",
                refetching,
                cx.listener(|this, _, _, cx| {
                    this.refetch(cx);
                    cx.notify();
                }),
            ))
            .child(body)
            .into_any_element()
    }
}
