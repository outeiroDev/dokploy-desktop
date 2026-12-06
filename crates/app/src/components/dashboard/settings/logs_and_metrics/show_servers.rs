//! ≈ `components/dashboard/settings/logs-and-metrics/show-servers.tsx`: tarxeta "Servers"
//! (que provedores usa cada servidor e o deploy/remove do axente Vector).

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use dokploy_api::routers::telemetry_provider;
use dokploy_api::schema::telemetry_provider::{TelemetryProvider, VectorAgentTarget};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::Disableable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::settings::servers::ui::{self, fetch};
use crate::components::icons::telemetry_provider_icons::telemetry_provider_icon;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::dialog_action;
use crate::components::ui::badge::{self, Variant as BadgeVariant};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};

/// `keyOf`: o servidor de Dokploy (`serverId: null`) é `"local"`.
pub fn key_of(server_id: Option<&str>) -> String {
    server_id.unwrap_or("local").to_string()
}

/// `providerLabel`: `"<nome> (logs and metrics | logs | metrics)"`.
pub fn provider_label(provider: &TelemetryProvider) -> String {
    let signals = if provider.signals.len() == 2 {
        "logs and metrics".to_string()
    } else {
        provider.signals.first().cloned().unwrap_or_default()
    };
    format!("{} ({signals})", provider.name)
}

/// `idsFor`: a selección local (ou a gardada), sen os provedores borrados desde entón.
pub fn ids_for(
    selection: &HashMap<String, Vec<String>>,
    providers: Option<&[TelemetryProvider]>,
    server_id: Option<&str>,
    saved: &[String],
) -> Vec<String> {
    let ids = selection.get(&key_of(server_id)).cloned().unwrap_or_else(|| saved.to_vec());
    match providers {
        Some(providers) => ids
            .into_iter()
            .filter(|id| providers.iter().any(|p| &p.telemetry_provider_id == id))
            .collect(),
        None => ids,
    }
}

/// `toggleProvider`: devolve a nova lista de ids do servidor.
pub fn toggle(current: &[String], telemetry_provider_id: &str) -> Vec<String> {
    if current.iter().any(|id| id == telemetry_provider_id) {
        current.iter().filter(|id| *id != telemetry_provider_id).cloned().collect()
    } else {
        current.iter().cloned().chain([telemetry_provider_id.to_string()]).collect()
    }
}

/// `visibleTargets`: sen provedores só quedan os servidores que aínda teñen algo.
pub fn visible_targets(targets: &[VectorAgentTarget], has_providers: bool) -> Vec<VectorAgentTarget> {
    targets
        .iter()
        .filter(|t| {
            has_providers
                || !t.telemetry_provider_ids.is_empty()
                || t.status == "running"
                || t.status == "not-running"
        })
        .cloned()
        .collect()
}

/// `hasEnabledSelected`
pub fn has_enabled_selected(ids: &[String], providers: &[TelemetryProvider]) -> bool {
    ids.iter()
        .any(|id| providers.iter().any(|p| &p.telemetry_provider_id == id && p.enabled))
}

/// `statusBadge`
fn status_badge(status: &str) -> Div {
    match status {
        "running" => badge::badge(BadgeVariant::Green, "Running"),
        "not-running" => badge::badge(BadgeVariant::Yellow, "Not running"),
        "stopped" => badge::badge(BadgeVariant::Secondary, "Not deployed"),
        _ => badge::badge(BadgeVariant::Destructive, "Unreachable"),
    }
}

pub struct ShowServers {
    /// `api.telemetryProvider.all`
    providers: Option<Vec<TelemetryProvider>>,
    /// `api.telemetryProvider.serverStatus` (`None` = "Checking servers...").
    targets: Option<Vec<VectorAgentTarget>>,
    selection: HashMap<String, Vec<String>>,
    pending_target: Option<String>,
    errors: HashMap<String, (SharedString, SharedString)>,
}

impl ShowServers {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            providers: None,
            targets: None,
            selection: HashMap::new(),
            pending_target: None,
            errors: HashMap::new(),
        };
        this.refetch(cx);
        this
    }

    /// `utils.telemetryProvider.all.invalidate()` + `serverStatus.invalidate()`.
    pub fn refetch(&mut self, cx: &mut Context<Self>) {
        fetch(cx, |c| async move { telemetry_provider::all(&c).await }, |this: &mut Self, r, _| {
            if let Ok(p) = r {
                this.providers = Some(p);
            }
        });
        self.refetch_status(cx);
    }

    fn refetch_status(&mut self, cx: &mut Context<Self>) {
        fetch(cx, |c| async move { telemetry_provider::server_status(&c).await }, |this: &mut Self, r, _| {
            // Coma react-query: un erro deixa os datos anteriores (ou a lista baleira).
            match r {
                Ok(t) => this.targets = Some(t),
                Err(_) => {
                    this.targets.get_or_insert_with(Vec::new);
                }
            }
        });
    }

    /// `utils.telemetryProvider.serverStatus.getData()`
    pub fn targets(&self) -> Vec<VectorAgentTarget> {
        self.targets.clone().unwrap_or_default()
    }

    /// `refreshStatus`: a tarefa aínda arranca xusto despois do deploy, así que volve
    /// mirar aos 8 s.
    fn refresh_status(&mut self, cx: &mut Context<Self>) {
        self.refetch_status(cx);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(8)).await;
            this.update(cx, |this, cx| this.refetch_status(cx)).ok();
        })
        .detach();
    }

    fn handle_deploy(&mut self, server_id: Option<String>, ids: Vec<String>, cx: &mut Context<Self>) {
        let key = key_of(server_id.as_deref());
        self.pending_target = Some(key.clone());
        self.errors.remove(&key);
        fetch(
            cx,
            move |c| async move { telemetry_provider::deploy_on_server(&c, server_id.as_deref(), &ids).await },
            move |this: &mut Self, r, cx| {
                this.pending_target = None;
                match r {
                    Ok(()) => {
                        sonner::success("Vector agent deployed", None, cx);
                    }
                    Err(err) => {
                        this.errors.insert(key, ("Deploy failed".into(), ui::message(&err)));
                    }
                }
                this.refresh_status(cx);
            },
        );
        cx.notify();
    }

    fn handle_remove(&mut self, server_id: Option<String>, cx: &mut Context<Self>) {
        let key = key_of(server_id.as_deref());
        self.pending_target = Some(key.clone());
        self.errors.remove(&key);
        fetch(
            cx,
            move |c| async move { telemetry_provider::remove_on_server(&c, server_id.as_deref()).await },
            move |this: &mut Self, r, cx| {
                this.pending_target = None;
                match r {
                    Ok(()) => {
                        sonner::success("Vector agent removed", None, cx);
                        this.selection.insert(key, Vec::new());
                    }
                    Err(err) => {
                        this.errors.insert(key, ("Remove failed".into(), ui::message(&err)));
                    }
                }
                this.refresh_status(cx);
            },
        );
        cx.notify();
    }

    fn target_card(&self, ix: usize, target: &VectorAgentTarget, cx: &mut Context<Self>) -> Div {
        let providers = self.providers.clone().unwrap_or_default();
        let has_providers = !providers.is_empty();
        let key = key_of(target.server_id.as_deref());
        let saved = target.telemetry_provider_ids.clone();
        let ids = ids_for(&self.selection, self.providers.as_deref(), target.server_id.as_deref(), &saved);
        let is_busy = self.pending_target.as_deref() == Some(key.as_str());
        let agent_deployed = target.status != "stopped";
        let enabled_selected = has_enabled_selected(&ids, &providers);
        let weak = cx.entity().downgrade();

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(target.name.clone()))
                    .when_some(target.ip_address.clone().filter(|ip| !ip.is_empty()), |el, ip| {
                        el.child(div().text_xs().text_color(color::muted_foreground()).child(ip))
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(status_badge(&target.status))
                    .when(agent_deployed, |el| {
                        let (weak, server_id) = (weak.clone(), target.server_id.clone());
                        el.child(
                            Button::new(("remove-vector", ix))
                                .variant(Variant::Ghost)
                                .size(Size::Sm)
                                .loading(is_busy)
                                .on_click(move |_, window, cx| {
                                    let (weak, server_id) = (weak.clone(), server_id.clone());
                                    dialog_action::confirm_destructive(
                                        window,
                                        cx,
                                        "Remove the Vector agent",
                                        "This server stops shipping logs and metrics until you deploy it again. Continue?",
                                        move |_, cx| {
                                            let server_id = server_id.clone();
                                            weak.update(cx, |this, cx| this.handle_remove(server_id, cx)).ok();
                                        },
                                    );
                                })
                                .child("Remove"),
                        )
                    }),
            );

        let provider_rows = providers.iter().enumerate().map(|(pix, provider)| {
            let checked = ids.contains(&provider.telemetry_provider_id);
            let disabled = !provider.enabled && !checked;
            let (weak, server_id, saved, pid) = (
                weak.clone(),
                target.server_id.clone(),
                saved.clone(),
                provider.telemetry_provider_id.clone(),
            );
            // `onCheckedChange` (tamén ao premer o `Label htmlFor`).
            let on_toggle = Rc::new(move |cx: &mut App| {
                let (server_id, saved, pid) = (server_id.clone(), saved.clone(), pid.clone());
                weak.update(cx, |this, cx| {
                    let current = ids_for(&this.selection, this.providers.as_deref(), server_id.as_deref(), &saved);
                    this.selection.insert(key_of(server_id.as_deref()), toggle(&current, &pid));
                    cx.notify();
                })
                .ok();
            });
            let id = format!("{key}-{}-{ix}-{pix}", provider.telemetry_provider_id);
            let on_label = on_toggle.clone();
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_sm()
                .when(!provider.enabled, |el| el.opacity(0.6))
                .child(
                    Checkbox::new(SharedString::from(id.clone()))
                        .checked(checked)
                        .disabled(disabled)
                        .on_click(move |_, _, cx| on_toggle(cx)),
                )
                .children(telemetry_provider_icon(&provider.provider_type, px(16.)))
                .child(
                    div()
                        .id(SharedString::from(format!("{id}-label")))
                        .when(!disabled, |el| el.cursor_pointer().on_click(move |_, _, cx| on_label(cx)))
                        .child(provider_label(provider)),
                )
                .when(!provider.enabled, |el| el.child(badge::badge(BadgeVariant::Secondary, "Disabled")))
        });

        let error = self.errors.get(&key).cloned().map(|(title, message)| {
            let copy = message.to_string();
            alert_block(
                AlertType::Error,
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .w_full()
                    .child(div().font_weight(FontWeight::MEDIUM).child(title))
                    .child(
                        div()
                            .id(("vector-error", ix))
                            .max_h(px(192.))
                            .overflow_y_scroll()
                            .p_2()
                            .rounded(radius::md())
                            .bg(color::alpha(color::background(), 0.5))
                            .font_family("monospace")
                            .text_xs()
                            .whitespace_normal()
                            .child(message),
                    )
                    .child(
                        Button::new(("copy-vector-error", ix))
                            .variant(Variant::Ghost)
                            .size(Size::Sm)
                            .on_click(move |_, _, cx| ui::copy(copy.clone(), "Error copied", cx))
                            .child(icon(Lucide::Copy).size_3p5())
                            .child("Copy"),
                    ),
            )
        });

        let deploy_row = has_providers.then(|| {
            let (weak, server_id, deploy_ids) = (weak.clone(), target.server_id.clone(), ids.clone());
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap_3()
                .when(!ids.is_empty() && !enabled_selected, |el| {
                    el.child(
                        div()
                            .text_xs()
                            .text_color(color::muted_foreground())
                            .child("Every selected provider is disabled — nothing would ship."),
                    )
                })
                .child(
                    Button::new(("deploy-vector", ix))
                        .size(Size::Sm)
                        .loading(is_busy)
                        .disabled(!enabled_selected)
                        .on_click(move |_, _, cx| {
                            let (server_id, ids) = (server_id.clone(), deploy_ids.clone());
                            weak.update(cx, |this, cx| this.handle_deploy(server_id, ids, cx)).ok();
                        })
                        .child(if agent_deployed || !saved.is_empty() { "Redeploy" } else { "Deploy" }),
                )
        });

        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .when(has_providers, |el| {
                        el.child(div().text_xs().font_weight(FontWeight::MEDIUM).child("Providers"))
                    })
                    .child(div().flex().flex_col().gap_2().children(provider_rows)),
            )
            .children(error)
            .children(deploy_row)
    }
}

impl Render for ShowServers {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let min_h = window.viewport_size().height * 0.15;
        let has_providers = self.providers.as_ref().is_some_and(|p| !p.is_empty());
        let empty = |text: &'static str| {
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .min_h(min_h)
                .child(icon(Lucide::Server).size_8().text_color(color::muted_foreground()))
                .child(div().text_base().text_center().text_color(color::muted_foreground()).child(text))
        };

        let content = match self.targets.clone() {
            None => div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .min_h(min_h)
                .text_sm()
                .text_color(color::muted_foreground())
                .child("Checking servers...")
                .child(ui::spinner("servers-checking")),
            Some(targets) => {
                let visible = visible_targets(&targets, has_providers);
                if !has_providers && visible.is_empty() {
                    empty("Add a provider first — there's nowhere to ship to yet")
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .children(visible.iter().enumerate().map(|(i, t)| self.target_card(i, t, cx)))
                        .when(visible.is_empty(), |el| el.child(empty("You don't have any server yet")))
                }
            }
        };

        div().w_full().child(
            card::card()
                .h_full()
                .bg(color::sidebar())
                .p_2p5()
                .w_full()
                .max_w(px(1024.))
                .mx_auto()
                .child(
                    card::inner()
                        .child(
                            card::card_header().child(card::icon_title(Lucide::Server, "Servers")).child(card::description(
                                "Pick which providers each server ships to, then deploy its Vector agent; a provider receives every signal it sends, and cAdvisor runs next to the agent on 127.0.0.1:4510 when metrics are shipped. Services deployed before Logs & Metrics need a redeploy to get the labels it uses; until then their logs and container metrics are not shipped from the Dokploy server.",
                            )),
                        )
                        .child(div().px_6().py_8().border_t_1().border_color(color::border()).child(content)),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use dokploy_api::schema::telemetry_provider::{TelemetryProvider, VectorAgentTarget};

    use super::{has_enabled_selected, ids_for, key_of, provider_label, toggle, visible_targets};

    fn provider(id: &str, enabled: bool, signals: &[&str]) -> TelemetryProvider {
        TelemetryProvider {
            telemetry_provider_id: id.into(),
            name: format!("P{id}"),
            enabled,
            signals: signals.iter().map(|s| (*s).to_string()).collect(),
            ..Default::default()
        }
    }

    fn target(server_id: Option<&str>, ids: &[&str], status: &str) -> VectorAgentTarget {
        VectorAgentTarget {
            server_id: server_id.map(Into::into),
            telemetry_provider_ids: ids.iter().map(|s| (*s).to_string()).collect(),
            status: status.into(),
            ..Default::default()
        }
    }

    #[test]
    fn labels() {
        assert_eq!(provider_label(&provider("1", true, &["logs", "metrics"])), "P1 (logs and metrics)");
        assert_eq!(provider_label(&provider("1", true, &["metrics"])), "P1 (metrics)");
        assert_eq!(key_of(None), "local");
        assert_eq!(key_of(Some("s1")), "s1");
    }

    #[test]
    fn selection_drops_deleted_providers() {
        let providers = [provider("a", true, &["logs"])];
        let saved = vec!["a".to_string(), "gone".to_string()];
        let mut selection = HashMap::new();
        assert_eq!(ids_for(&selection, Some(&providers), None, &saved), vec!["a"]);
        assert_eq!(ids_for(&selection, None, None, &saved), saved);
        selection.insert("local".to_string(), Vec::new());
        assert!(ids_for(&selection, Some(&providers), None, &saved).is_empty());
    }

    #[test]
    fn toggles_and_enabled() {
        let ids = toggle(&[], "a");
        assert_eq!(ids, vec!["a"]);
        assert!(toggle(&ids, "a").is_empty());
        let providers = [provider("a", false, &["logs"]), provider("b", true, &["logs"])];
        assert!(!has_enabled_selected(&["a".into()], &providers));
        assert!(has_enabled_selected(&["a".into(), "b".into()], &providers));
    }

    #[test]
    fn visible_without_providers() {
        let targets = [
            target(None, &[], "stopped"),
            target(Some("s1"), &["x"], "stopped"),
            target(Some("s2"), &[], "running"),
            target(Some("s3"), &[], "not-running"),
            target(Some("s4"), &[], "unknown"),
        ];
        assert_eq!(visible_targets(&targets, true).len(), 5);
        let visible: Vec<_> = visible_targets(&targets, false).into_iter().map(|t| t.server_id).collect();
        assert_eq!(visible, vec![Some("s1".into()), Some("s2".into()), Some("s3".into())]);
    }
}
