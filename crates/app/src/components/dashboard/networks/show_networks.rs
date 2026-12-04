//! ≈ `components/dashboard/networks/show-networks.tsx`
//!
//! Pendente: os diálogos `HandleNetwork` (crear/editar) e `SyncNetworks` (importar
//! redes existentes en Docker); os botóns amosan un aviso.

use std::collections::HashSet;

use chrono::{DateTime, Local};
use dokploy_api::routers::network;
use dokploy_api::schema::docker::{IpamConfig, Network};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::docker::cell;
use crate::components::shared::dialog_action;
use crate::components::ui::badge::{Variant as Badge, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon, trash_2};
use crate::components::dashboard::docker::ui::select::{SelectOption, select};
use crate::components::dashboard::docker::ui::table::{self, Column, TableState, Width};
use crate::components::dashboard::docker::ui::card;
use crate::components::ui::input;
use crate::globals::color;
use crate::utils::api;

const COLUMNS: [Column; 7] = [
    Column::new("Name", Width::Flex(1.6)),
    Column::new("Driver", Width::Fixed(150.)),
    Column::new("Subnet", Width::Flex(1.2)),
    Column::new("Internal", Width::Fixed(110.)),
    Column::new("Attachable", Width::Fixed(120.)),
    Column::new("Created", Width::Fixed(120.)),
    Column::plain("Actions", Width::Fixed(110.)).right(),
];

/// `getIpamEntries`: entradas IPAM con algún dato.
fn ipam(n: &Network) -> Vec<IpamConfig> {
    n.ipam
        .as_ref()
        .map(|i| {
            i.config
                .iter()
                .filter(|c| c.subnet.is_some() || c.gateway.is_some() || c.ip_range.is_some())
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

fn created(n: &Network) -> String {
    DateTime::parse_from_rfc3339(&n.created_at)
        .map(|d| d.with_timezone(&Local).format("%d/%m/%Y").to_string())
        .unwrap_or_else(|_| n.created_at.clone())
}

pub struct ShowNetworks {
    server_id: Option<String>,
    networks: Option<Vec<Network>>,
    /// `Some` despois de "Verify": ids que faltan en Docker.
    missing: Option<HashSet<String>>,
    verifying: bool,
    search: Entity<InputState>,
    driver: String,
    table: TableState,
    _input: Subscription,
}

fn pending(window: &mut Window, cx: &mut App, what: &'static str) {
    dialog_action::error(window, cx, what, "Not available yet in dokploy-desk.");
}

impl ShowNetworks {
    pub fn new(server_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = input::state("Search by name, subnet, gateway...", window, cx);
        let _input = cx.subscribe_in(&search, window, |this, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.table.page = 0;
                cx.notify();
            }
        });
        let mut this = Self {
            server_id,
            networks: None,
            missing: None,
            verifying: false,
            search,
            driver: "all".into(),
            table: TableState::new(None, 10),
            _input,
        };
        this.load(cx);
        this
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let server = self.server_id.clone();
        let request = api::call(cx, move |c| async move { network::all(&c, server.as_deref()).await });
        cx.spawn(async move |this, cx| {
            let list = request.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                this.networks = Some(list);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `onVerify`: compara as redes de Dokploy coas de Docker.
    fn verify(&mut self, notify: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.verifying = true;
        cx.notify();
        let server = self.server_id.clone();
        let request = api::call(cx, move |c| async move { network::networks_to_sync(&c, server.as_deref()).await });
        let weak = cx.entity().downgrade();
        window
            .spawn(cx, async move |cx| {
                let result = request.await;
                cx.update(|window, cx| {
                    let summary = result.as_ref().map(|r| r.missing.len()).map_err(|e| format!("{e:#}"));
                    weak.update(cx, |this, cx| {
                        this.verifying = false;
                        if let Ok(r) = result {
                            this.missing = Some(r.missing.into_iter().map(|m| m.network_id).collect());
                        }
                        cx.notify();
                    })
                    .ok();
                    if notify {
                        match summary {
                            Ok(0) => dialog_action::success(window, cx, "All networks exist in Docker"),
                            Ok(n) => dialog_action::error(
                                window,
                                cx,
                                "Networks missing in Docker",
                                format!("{n} network(s) exist in Dokploy but not in Docker."),
                            ),
                            Err(err) => dialog_action::error(window, cx, "Error verifying networks", err),
                        }
                    }
                })
                .ok();
            })
            .detach();
    }

    /// Recarga tras unha mutation (e volve verificar se xa se verificara).
    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.load(cx);
        if self.missing.is_some() {
            self.verify(false, window, cx);
        }
    }

    fn rows(&self, cx: &App) -> Vec<Network> {
        let q = self.search.read(cx).value().to_lowercase();
        let mut rows: Vec<Network> = self
            .networks
            .iter()
            .flatten()
            .filter(|n| self.driver == "all" || n.driver == self.driver)
            .filter(|n| {
                q.trim().is_empty()
                    || n.name.to_lowercase().contains(&q)
                    || ipam(n).iter().any(|c| {
                        [&c.subnet, &c.gateway, &c.ip_range]
                            .iter()
                            .any(|v| v.as_deref().unwrap_or("").to_lowercase().contains(&q))
                    })
            })
            .cloned()
            .collect();
        let subnet = |n: &Network| ipam(n).first().and_then(|c| c.subnet.clone()).unwrap_or_default();
        self.table.sort(&mut rows, |col, a, b| match col {
            0 => a.name.cmp(&b.name),
            1 => a.driver.cmp(&b.driver),
            2 => subnet(a).cmp(&subnet(b)),
            3 => a.internal.cmp(&b.internal),
            4 => a.attachable.cmp(&b.attachable),
            _ => a.created_at.cmp(&b.created_at),
        });
        rows
    }

    fn name_cell(&self, n: &Network, i: usize, cx: &mut Context<Self>) -> Div {
        let mut el = div()
            .flex()
            .flex_col()
            .gap_1()
            .min_w_0()
            .child(cell::truncate(n.name.clone()).font_weight(FontWeight::MEDIUM));
        if let Some(missing) = &self.missing {
            if missing.contains(&n.network_id) {
                let (id, name) = (n.network_id.clone(), n.name.clone());
                el = el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(badge(Badge::Red, "Missing in Docker"))
                        .child(
                            Button::new(("recreate", i))
                                .variant(Variant::Outline)
                                .size(Size::Sm)
                                .on_click(cx.listener(move |_, _, window, cx| {
                                    let (id, name) = (id.clone(), name.clone());
                                    let weak = cx.entity().downgrade();
                                    let request = api::call(cx, move |c| async move { network::recreate(&c, &id).await });
                                    dialog_action::run(
                                        window,
                                        cx,
                                        request,
                                        format!("Network \"{name}\" recreated in Docker"),
                                        "Error recreating network",
                                        move |window, cx| {
                                            weak.update(cx, |this, cx| this.refresh(window, cx)).ok();
                                        },
                                    );
                                }))
                                .child(icon(Lucide::RefreshCw))
                                .child("Recreate"),
                        ),
                );
            } else {
                el = el.child(badge(Badge::Green, "In sync"));
            }
        }
        el
    }
}

impl Render for ShowNetworks {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_networks = self.networks.as_ref().is_some_and(|n| !n.is_empty());
        let create_button = |id: &'static str| {
            Button::new(id)
                .on_click(|_, window, cx| pending(window, cx, "Create Network"))
                .child(icon(Lucide::Plus))
                .child("Create Network")
        };

        let action = div()
            .flex()
            .items_center()
            .gap_2()
            .when(has_networks, |el| {
                el.child(
                    Button::new("verify")
                        .variant(Variant::Outline)
                        .disabled(self.verifying)
                        .on_click(cx.listener(|this, _, window, cx| this.verify(true, window, cx)))
                        .child(icon(if self.verifying { Lucide::LoaderCircle } else { Lucide::ShieldCheck }))
                        .child("Verify"),
                )
            })
            .child(
                Button::new("sync-networks")
                    .variant(Variant::Outline)
                    .on_click(|_, window, cx| pending(window, cx, "Sync Networks"))
                    .child(icon(Lucide::RefreshCw))
                    .child("Sync"),
            )
            .when(has_networks, |el| el.child(create_button("create-network")));

        let content = match &self.networks {
            None => card::loading(px(400.)).into_any_element(),
            Some(list) if list.is_empty() => card::empty(
                Lucide::Network,
                "No networks yet",
                "Create Docker networks for your organization and optionally attach them to a server. Add your first network to get started.",
                px(400.),
            )
            .child(create_button("create-network-empty"))
            .into_any_element(),
            Some(_) => {
                let rows = self.rows(cx);
                let len = rows.len();
                let range = self.table.range(len);
                let count = range.len();
                let body: Vec<AnyElement> = if rows.is_empty() {
                    vec![table::message_row("No networks match your filters.").into_any_element()]
                } else {
                    rows[range]
                        .iter()
                        .enumerate()
                        .map(|(i, n)| {
                            let subnets = ipam(n);
                            let subnet_cell = if subnets.is_empty() {
                                cell::muted("Auto").into_any_element()
                            } else {
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .children(subnets.iter().map(|c| {
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(cell::mono(c.subnet.clone().unwrap_or("-".into()), cx).text_color(color::foreground()))
                                            .when_some(c.gateway.clone(), |el, g| el.child(cell::small(format!("gw {g}"))))
                                    }))
                                    .into_any_element()
                            };
                            let (id, name) = (n.network_id.clone(), n.name.clone());
                            let actions = div()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap_3()
                                .child(
                                    Button::new(("network-edit", i))
                                        .variant(Variant::Ghost)
                                        .size(Size::IconSm)
                                        .on_click(|_, window, cx| pending(window, cx, "Edit Network"))
                                        .child(icon(Lucide::PenLine)),
                                )
                                .child(
                                    Button::new(("network-delete", i))
                                        .variant(Variant::Ghost)
                                        .size(Size::IconSm)
                                        .on_click(cx.listener(move |_, _, window, cx| {
                                            let (id, name) = (id.clone(), name.clone());
                                            let weak = cx.entity().downgrade();
                                            dialog_action::confirm(
                                                window,
                                                cx,
                                                "Delete network",
                                                format!(
                                                    "The network \"{name}\" will be removed from Docker and Dokploy. This action cannot be undone."
                                                ),
                                                move |window, cx| {
                                                    let (id, weak) = (id.clone(), weak.clone());
                                                    let request = api::call(cx, move |c| async move { network::remove(&c, &id).await });
                                                    dialog_action::run(window, cx, request, "Network deleted", "Error deleting network", move |window, cx| {
                                                        weak.update(cx, |this, cx| this.refresh(window, cx)).ok();
                                                    });
                                                },
                                            );
                                        }))
                                        .child(trash_2().text_color(color::destructive())),
                                );
                            table::row(
                                ("network", i),
                                &COLUMNS,
                                vec![
                                    self.name_cell(n, i, cx).into_any_element(),
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(badge(Badge::Outline, n.driver.clone()))
                                        .child(cell::small(if n.driver == "overlay" { "swarm" } else { "local" }))
                                        .into_any_element(),
                                    subnet_cell,
                                    cell::muted(if n.internal { "Yes" } else { "No" }).into_any_element(),
                                    cell::muted(if n.attachable { "Yes" } else { "No" }).into_any_element(),
                                    cell::muted(created(n)).into_any_element(),
                                    actions.into_any_element(),
                                ],
                                i + 1 == count,
                            )
                            .into_any_element()
                        })
                        .collect()
                };
                let this = cx.entity().downgrade();
                let header = table::header(&COLUMNS, {
                    let this = this.clone();
                    move |col, _, cx| {
                        this.update(cx, |this, cx| {
                            this.table.toggle_sort(*col);
                            cx.notify();
                        })
                        .ok();
                    }
                });
                let drivers = vec![
                    SelectOption::new("all", "All drivers"),
                    SelectOption::new("bridge", "bridge"),
                    SelectOption::new("overlay", "overlay"),
                ];
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(input::input(&self.search, px(320.)))
                            .child(select("driver-filter", px(150.), drivers, &self.driver, {
                                let this = this.clone();
                                move |value, _, cx| {
                                    this.update(cx, |this, cx| {
                                        this.driver = value.to_string();
                                        this.table.page = 0;
                                        cx.notify();
                                    })
                                    .ok();
                                }
                            })),
                    )
                    .child(table::table(header, body))
                    .children(table::pagination("networks", self.table, len, move |page, _, cx| {
                        this.update(cx, |this, cx| {
                            this.table.page = *page;
                            cx.notify();
                        })
                        .ok();
                    }))
                    .into_any_element()
            }
        };

        card::outer().child(
            card::inner()
                .child(card::header(
                    card::title(Lucide::Network, "Networks"),
                    card::description("Manage the Docker networks of the selected server."),
                    Some(action.into_any_element()),
                ))
                .child(card::content().child(content)),
        )
    }
}
