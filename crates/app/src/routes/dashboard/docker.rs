//! `/dashboard/docker` · `apps/dokploy/src/routes/dashboard/docker.tsx`
//!
//! `<ServerFilter>` + pestanas (containers, swarm → overview/containers/nodes,
//! images, volumes, networks, events, disk-usage, health). `?tab=`, `?subtab=` e
//! `?serverId=` chegan dende a ruta; despois o cambio de pestana é local.

use gpui_kit::*;

use crate::components::dashboard::docker::disk_usage::show_disk_usage::ShowDiskUsage;
use crate::components::dashboard::docker::events::show_docker_events::ShowDockerEvents;
use crate::components::dashboard::docker::health::show_health::ShowHealth;
use crate::components::dashboard::docker::images::show_images::ShowImages;
use crate::components::dashboard::docker::show::show_containers::ShowContainers;
use crate::components::dashboard::docker::volumes::show_volumes::ShowVolumes;
use crate::components::dashboard::networks::show_networks::ShowNetworks;
use crate::components::dashboard::settings::cluster::nodes::show_nodes::ShowNodes;
use crate::components::dashboard::swarm::containers::show_swarm_containers::ShowSwarmContainers;
use crate::components::dashboard::swarm::monitoring_card::SwarmMonitorCard;
use crate::components::shared::server_filter::{ServerFilter, ServerFilterEvent};
use crate::components::dashboard::docker::ui::card;
use crate::components::dashboard::docker::ui::tabs::tabs_list;
use crate::utils::session;

const DEFAULT_TAB: &str = "containers";
const DEFAULT_SWARM_TAB: &str = "overview";

const TABS: [(&str, &str); 8] = [
    ("containers", "Containers"),
    ("swarm", "Swarm"),
    ("images", "Images"),
    ("volumes", "Volumes"),
    ("networks", "Networks"),
    ("events", "Events"),
    ("disk-usage", "Disk Usage"),
    ("health", "Health"),
];

const SWARM_TABS: [(&str, &str); 3] = [("overview", "Overview"), ("containers", "Containers"), ("nodes", "Nodes")];

pub fn page(
    tab: Option<String>,
    subtab: Option<String>,
    server_id: Option<String>,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    cx.new(|cx| DockerPage::new(tab, subtab, server_id, window, cx)).into()
}

pub struct DockerPage {
    filter: Entity<ServerFilter>,
    server_id: Option<String>,
    tab: String,
    subtab: String,
    /// Contido da pestana actual (montado cando o filtro de servidor xa resolveu).
    view: Option<AnyView>,
    _filter: Subscription,
    _session: Subscription,
}

impl DockerPage {
    fn new(
        tab: Option<String>,
        subtab: Option<String>,
        server_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let filter = cx.new(|cx| ServerFilter::new(server_id, cx));
        let _filter = cx.subscribe_in(&filter, window, |this, _, ev: &ServerFilterEvent, window, cx| {
            let ServerFilterEvent::Changed(server) = ev;
            this.server_id = server.clone();
            this.rebuild(window, cx);
        });
        let session = session::session(cx);
        Self {
            filter,
            server_id: None,
            tab: tab.unwrap_or_else(|| DEFAULT_TAB.into()),
            subtab: subtab.unwrap_or_else(|| DEFAULT_SWARM_TAB.into()),
            view: None,
            _filter,
            _session: cx.observe(&session, |_, _, cx| cx.notify()),
        }
    }

    /// `canSeeHealth`: a pestana Health precisa `docker.read` e `server.read`.
    fn can_see_health(cx: &App) -> bool {
        let p = &session::session(cx).read(cx).permissions;
        p.can("docker", "read") && p.can("server", "read")
    }

    fn active_tab(&self, cx: &App) -> &str {
        if self.tab == "health" && !Self::can_see_health(cx) {
            DEFAULT_TAB
        } else {
            &self.tab
        }
    }

    fn rebuild(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let server = self.server_id.clone();
        let view: AnyView = match self.active_tab(cx) {
            "swarm" => match self.subtab.as_str() {
                "containers" => cx.new(|cx| ShowSwarmContainers::new(server, cx)).into(),
                "nodes" => cx.new(|cx| ShowNodes::new(server, cx)).into(),
                _ => cx.new(|cx| SwarmMonitorCard::new(server, cx)).into(),
            },
            "images" => cx.new(|cx| ShowImages::new(server, window, cx)).into(),
            "volumes" => cx.new(|cx| ShowVolumes::new(server, window, cx)).into(),
            "networks" => cx.new(|cx| ShowNetworks::new(server, window, cx)).into(),
            "events" => cx.new(|cx| ShowDockerEvents::new(server, window, cx)).into(),
            "disk-usage" => cx.new(|cx| ShowDiskUsage::new(server, window, cx)).into(),
            "health" => cx.new(|cx| ShowHealth::new(server, cx)).into(),
            _ => cx.new(|cx| ShowContainers::new(server, window, cx)).into(),
        };
        self.view = Some(view);
        cx.notify();
    }
}

impl Render for DockerPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(blocking) = self.filter.read(cx).blocking_state(cx) {
            return div().w_full().child(blocking);
        }
        let this = cx.entity().downgrade();
        let tabs: Vec<(&str, &str)> = TABS
            .iter()
            .copied()
            .filter(|(v, _)| *v != "health" || Self::can_see_health(cx))
            .collect();
        let active = self.active_tab(cx).to_string();

        let tab_list = tabs_list("docker-tabs", &tabs, &active, {
            let this = this.clone();
            move |value, window, cx| {
                let value = value.to_string();
                this.update(cx, |this, cx| {
                    // `setTab`: cambiar de pestana limpa a subpestana.
                    this.tab = value;
                    this.subtab = DEFAULT_SWARM_TAB.into();
                    this.rebuild(window, cx);
                })
                .ok();
            }
        });

        let swarm_tabs = (active == "swarm").then(|| {
            tabs_list("swarm-tabs", &SWARM_TABS, &self.subtab, move |value, window, cx| {
                let value = value.to_string();
                this.update(cx, |this, cx| {
                    this.subtab = value;
                    this.rebuild(window, cx);
                })
                .ok();
            })
        });

        let content = match (&self.view, swarm_tabs) {
            (Some(view), Some(swarm_tabs)) => {
                let inner = if self.subtab == "containers" {
                    // `<Card className="bg-sidebar p-2.5"><div className="bg-background shadow-md p-6">`
                    card::outer()
                        .child(card::inner().p_6().child(view.clone()))
                        .into_any_element()
                } else {
                    view.clone().into_any_element()
                };
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().flex().child(swarm_tabs))
                    .child(div().mt_2().child(inner))
                    .into_any_element()
            }
            (Some(view), None) => view.clone().into_any_element(),
            (None, _) => div().into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .child(self.filter.clone())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().flex().child(tab_list))
                    .child(div().mt_2().child(content)),
            )
    }
}
