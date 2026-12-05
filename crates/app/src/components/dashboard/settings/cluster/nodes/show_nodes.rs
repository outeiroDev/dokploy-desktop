//! ≈ `components/dashboard/settings/cluster/nodes/show-nodes.tsx` (Swarm → Nodes).
//!
//! Pendente: `AddNode` (comandos para unir managers/workers); o botón amosa un aviso.

use chrono::DateTime;
use dokploy_api::routers::{cluster, registry};
use dokploy_api::schema::docker::ClusterNode;
use gpui_kit::component::button::{Button as KitButton, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::*;

use crate::components::shared::{dialog_action, json_dialog};
use crate::components::ui::badge::{Variant as Badge, badge};
use crate::components::ui::button::Button;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::table::{self, Column, Width};
use crate::components::ui::card;
use crate::globals::{color, radius};
use crate::utils::date::format_distance_to_now;
use crate::utils::{api, session};

const COLUMNS: [Column; 7] = [
    Column::plain("Hostname", Width::Flex(1.6)),
    Column::plain("Status", Width::Flex(0.8)).right(),
    Column::plain("Role", Width::Flex(0.8)).right(),
    Column::plain("Availability", Width::Flex(0.9)).right(),
    Column::plain("Engine Version", Width::Flex(1.)).right(),
    Column::plain("Created", Width::Flex(1.1)).right(),
    Column::plain("Actions", Width::Fixed(90.)).right(),
];

pub struct ShowNodes {
    server_id: Option<String>,
    nodes: Option<Vec<ClusterNode>>,
    has_registry: bool,
    _session: Subscription,
}

impl ShowNodes {
    pub fn new(server_id: Option<String>, cx: &mut Context<Self>) -> Self {
        let session = session::session(cx);
        let mut this = Self {
            server_id,
            nodes: None,
            has_registry: false,
            _session: cx.observe(&session, |_, _, cx| cx.notify()),
        };
        let registries = api::call(cx, |c| async move { registry::all(&c).await });
        cx.spawn(async move |this, cx| {
            let has = registries.await.is_ok_and(|r| !r.is_empty());
            this.update(cx, |this, cx| {
                this.has_registry = has;
                cx.notify();
            })
            .ok();
        })
        .detach();
        this.load(cx);
        this
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let server = self.server_id.clone();
        let request = api::call(cx, move |c| async move { cluster::get_nodes(&c, server.as_deref()).await });
        cx.spawn(async move |this, cx| {
            let nodes = request.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                this.nodes = Some(nodes);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn actions(&self, node: &ClusterNode, i: usize, can_delete: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let data = serde_json::to_value(&node.rest).unwrap_or_default();
        let mut full = data.clone();
        if let serde_json::Value::Object(map) = &mut full {
            map.insert("ID".into(), node.id.clone().into());
            map.insert("Spec".into(), node.spec.clone());
            map.insert("Description".into(), node.description.clone());
            map.insert("Status".into(), node.status.clone());
            map.insert("ManagerStatus".into(), node.manager_status.clone());
        }
        let is_leader = node.manager_status["Leader"].as_bool().unwrap_or(false);
        let (id, server) = (node.id.clone(), self.server_id.clone());
        let weak = cx.entity().downgrade();
        KitButton::new(("node-actions", i))
            .ghost()
            .icon(Lucide::Ellipsis)
            .dropdown_menu(move |menu, _, _| {
                let full = full.clone();
                let menu = menu.label("Actions").item(PopupMenuItem::new("Show Node Data").on_click(move |_, window, cx| {
                    let full = full.clone();
                    json_dialog::open(window, cx, "Node Data", "See in detail the metadata of this node", async move { Ok(full) });
                }));
                if is_leader || !can_delete {
                    return menu;
                }
                let (id, server, weak) = (id.clone(), server.clone(), weak.clone());
                menu.item(PopupMenuItem::new("Delete").on_click(move |_, window, cx| {
                    let (id, server, weak) = (id.clone(), server.clone(), weak.clone());
                    dialog_action::confirm(
                        window,
                        cx,
                        "Delete Node",
                        "Are you sure you want to delete this node from the cluster?",
                        move |window, cx| {
                            let (id, server, weak) = (id.clone(), server.clone(), weak.clone());
                            let request = api::call(cx, move |c| async move { cluster::remove_worker(&c, &id, server.as_deref()).await });
                            dialog_action::run(window, cx, request, "Node deleted successfully", "Error deleting node", move |_, cx| {
                                weak.update(cx, |this, cx| this.load(cx)).ok();
                            });
                        },
                    );
                }))
            })
    }
}

impl Render for ShowNodes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let permissions = session::session(cx).read(cx).permissions.clone();
        let can_create = permissions.can("server", "create");
        let can_delete = permissions.can("server", "delete");

        let content = match &self.nodes {
            None => div()
                .flex()
                .items_center()
                .justify_center()
                .w_full()
                .h(px(400.))
                .child(icon(Lucide::LoaderCircle).size_8().text_color(color::muted_foreground()))
                .into_any_element(),
            Some(_) if !self.has_registry => div()
                .flex()
                .flex_col()
                .items_center()
                .gap_3()
                .child(icon(Lucide::Lock).size_8().text_color(color::muted_foreground()))
                .child(
                    div()
                        .text_base()
                        .text_color(color::muted_foreground())
                        .child("To add nodes to your cluster, you need to configure at least one registry."),
                )
                .child(
                    div()
                        .mt_2p5()
                        .p_4()
                        .rounded(radius::lg())
                        .border_1()
                        .border_color(color::border())
                        .text_sm()
                        .text_color(color::muted_foreground())
                        .child("• Docker Registry: Use custom registries like Docker Hub, DigitalOcean Registry, etc."),
                )
                .into_any_element(),
            Some(nodes) => {
                let nodes = nodes.clone();
                let count = nodes.len();
                let rows: Vec<AnyElement> = nodes
                    .iter()
                    .enumerate()
                    .map(|(i, n)| {
                        let is_manager = n.spec["Role"].as_str() == Some("manager");
                        let created = n
                            .created_at
                            .as_deref()
                            .and_then(|d| DateTime::parse_from_rfc3339(d).ok())
                            .map_or(String::new(), |d| format!("Created {}", format_distance_to_now(d.to_utc())));
                        let text = |v: &serde_json::Value| div().child(v.as_str().unwrap_or("").to_string());
                        table::data_row(
                            ("node", i),
                            &COLUMNS,
                            vec![
                                text(&n.description["Hostname"]).into_any_element(),
                                text(&n.status["State"]).into_any_element(),
                                badge(
                                    if is_manager { Badge::Default } else { Badge::Secondary },
                                    n.spec["Role"].as_str().unwrap_or("").to_string(),
                                )
                                .into_any_element(),
                                text(&n.spec["Availability"]).into_any_element(),
                                text(&n.description["Engine"]["EngineVersion"]).into_any_element(),
                                div().text_sm().child(created).into_any_element(),
                                self.actions(n, i, can_delete, cx).into_any_element(),
                            ],
                            i + 1 == count,
                        )
                        .into_any_element()
                    })
                    .collect();
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(table::data_table(table::sortable_header(&COLUMNS, |_, _, _| {}), rows).border_0())
                    .child(
                        div()
                            .w_full()
                            .text_center()
                            .text_sm()
                            .text_color(color::muted_foreground())
                            .child("A list of your managers / workers."),
                    )
                    .into_any_element()
            }
        };

        card::outer().child(
            card::inner()
                .child(card::header_with_action(
                    card::icon_title(Lucide::Boxes, "Cluster"),
                    card::description("Add nodes to your cluster"),
                    (self.has_registry && can_create).then(|| {
                        Button::new("add-node")
                            .on_click(|_, window, cx| {
                                dialog_action::error(window, cx, "Add Node", "Not available yet in dokploy-desk.")
                            })
                            .child(icon(Lucide::Plus))
                            .child("Add Node")
                            .into_any_element()
                    }),
                ))
                .child(card::content_bordered().min_h(px(320.)).child(content)),
        )
    }
}
