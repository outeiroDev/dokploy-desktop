//! ≈ `components/dashboard/networks/assign-compose-networks.tsx`: tarxeta "Networks"
//! da pestana Advanced do compose (redes por servizo e `dokploy-network`).

use dokploy_api::routers::{compose, network};
use dokploy_api::schema::compose::ServiceNetwork;
use dokploy_api::schema::docker::Network;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::advanced::form;
use crate::components::dashboard::compose::compose_query::{self, ComposeQuery};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::dialog_action;
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, dropdown_menu, sonner, switch};
use crate::globals::{color, radius};
use crate::utils::api;

pub struct AssignComposeNetworks {
    compose_id: String,
    query: Entity<ComposeQuery>,
    /// `"cache" | "fetch"`
    cache_type: &'static str,
    /// `compose.loadServices`
    services: Option<Vec<String>>,
    services_error: bool,
    refetching: bool,
    /// `network.all({ serverId })` (`enabled: compose !== undefined`).
    networks: Option<Vec<Network>>,
    /// Valores do formulario (`services[]`) e os do último `form.reset` (para `isDirty`).
    rows: Vec<ServiceNetwork>,
    initial: Vec<ServiceNetwork>,
    /// `serviceNetworks` co que se fixo o último reset.
    reset_from: Option<Vec<ServiceNetwork>>,
    /// Selector de redes aberto (índice da fila) e o seu buscador.
    open: Option<usize>,
    closed_at: Option<std::time::Instant>,
    search: Entity<InputState>,
    pending: bool,
    _subs: Vec<Subscription>,
}

impl AssignComposeNetworks {
    pub fn new(compose_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = compose_query::get(&compose_id, cx);
        let search = form::input_state("Search networks...", window, cx);
        let subs = vec![
            cx.observe(&query, |this, _, cx| this.sync(cx)),
            cx.subscribe(&search, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        let mut this = Self {
            compose_id,
            query,
            cache_type: "cache",
            services: None,
            services_error: false,
            refetching: false,
            networks: None,
            rows: Vec::new(),
            initial: Vec::new(),
            reset_from: None,
            open: None,
            closed_at: None,
            search,
            pending: false,
            _subs: subs,
        };
        this.load_services(cx);
        this.sync(cx);
        this
    }

    fn load_services(&mut self, cx: &mut Context<Self>) {
        let (id, kind) = (self.compose_id.clone(), self.cache_type);
        let request = api::call(cx, move |c| async move { compose::load_services(&c, &id, kind).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.refetching = false;
                match result {
                    Ok(list) => {
                        this.services_error = false;
                        this.services = Some(list);
                        this.reset_from = None;
                        this.sync(cx);
                    }
                    Err(_) => this.services_error = true,
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `onRetry`: volve ler os servizos clonando o repositorio (`type: "fetch"`).
    fn retry(&mut self, cx: &mut Context<Self>) {
        self.cache_type = "fetch";
        self.refetching = true;
        cx.notify();
        self.load_services(cx);
    }

    /// Carga as redes cando hai compose e fai o `form.reset` cos servizos.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let Some(data) = self.query.read(cx).data().cloned() else { return };
        if self.networks.is_none() {
            self.networks = Some(Vec::new());
            let server_id = data.server_id.clone();
            let request = api::call(cx, move |c| async move { network::all(&c, server_id.as_deref()).await });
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
        let Some(services) = self.services.clone() else { return };
        let saved = data.service_networks.clone().unwrap_or_default();
        if self.reset_from.as_ref() == Some(&saved) {
            return;
        }
        self.rows = services
            .iter()
            .map(|name| {
                saved
                    .iter()
                    .find(|s| &s.service_name == name)
                    .map(|s| ServiceNetwork {
                        service_name: name.clone(),
                        ..s.clone()
                    })
                    .unwrap_or_else(|| ServiceNetwork {
                        service_name: name.clone(),
                        ..Default::default()
                    })
            })
            .collect();
        self.initial = self.rows.clone();
        self.reset_from = Some(saved);
        cx.notify();
    }

    fn available_networks(&self, cx: &App) -> Vec<Network> {
        let allows_bridge = self.query.read(cx).data().and_then(|d| d.compose_type.as_deref()) == Some("docker-compose");
        self.networks
            .iter()
            .flatten()
            .filter(|n| allows_bridge || n.driver == "overlay")
            .cloned()
            .collect()
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let isolated = self.query.read(cx).data().and_then(|d| d.isolated_deployment).unwrap_or(false);
        let service_networks: Vec<ServiceNetwork> = self
            .rows
            .iter()
            .cloned()
            .map(|mut s| {
                if isolated && s.detach_dokploy_network {
                    s.attach_dokploy_network = false;
                }
                s
            })
            .filter(|s| !s.network_ids.is_empty() || s.detach_dokploy_network || s.attach_dokploy_network)
            .collect();
        let input = serde_json::json!({ "composeId": self.compose_id, "serviceNetworks": service_networks });
        self.pending = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { compose::update(&c, &input).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Networks updated. Redeploy the compose to apply them.", None, cx);
                        compose_query::refetch(&this.query, cx);
                    }
                    Err(err) => {
                        dialog_action::error(window, cx, "Error updating networks", form::error_message(&err));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn toggle_network(&mut self, row: usize, network_id: &str, cx: &mut Context<Self>) {
        if let Some(r) = self.rows.get_mut(row) {
            if let Some(pos) = r.network_ids.iter().position(|id| id == network_id) {
                r.network_ids.remove(pos);
            } else {
                r.network_ids.push(network_id.to_string());
            }
        }
        cx.notify();
    }

    /// Popover cos checkboxes das redes (`Command` + `CommandItem`).
    fn network_picker(&self, row: usize, available: &[Network], cx: &mut Context<Self>) -> AnyElement {
        let selected_ids = self.rows[row].network_ids.clone();
        let open = self.open == Some(row);
        let count = available.iter().filter(|n| selected_ids.contains(&n.network_id)).count();
        let label = if count > 0 {
            format!("{count} network{} selected", if count > 1 { "s" } else { "" })
        } else {
            "Select networks...".into()
        };
        let trigger = div()
            .id(("networks-trigger", row))
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .h_10()
            .px_4()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::input())
            .bg(color::alpha(color::input(), if open { 0.5 } else { 0.3 }))
            .hover(|s| s.bg(color::alpha(color::input(), 0.5)))
            .text_sm()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                let just_closed = this.closed_at.is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(200));
                this.open = if this.open == Some(row) || just_closed { None } else { Some(row) };
                cx.notify();
            }))
            .child(div().text_color(color::muted_foreground()).child(label))
            .child(icon(Lucide::ChevronsUpDown).ml_2().opacity(0.5));

        let menu = open.then(|| {
            let query = self.search.read(cx).value().to_lowercase();
            let items = available
                .iter()
                .filter(|n| query.is_empty() || n.name.to_lowercase().contains(&query))
                .enumerate()
                .map(|(i, n)| {
                    let is_selected = selected_ids.contains(&n.network_id);
                    let id = n.network_id.clone();
                    let id2 = id.clone();
                    dropdown_menu::item(("network-item", row * 1000 + i))
                        .py_1p5()
                        .on_click(cx.listener(move |this, _, _, cx| this.toggle_network(row, &id, cx)))
                        .child(
                            Checkbox::new(("network-check", row * 1000 + i))
                                .checked(is_selected)
                                .on_click(cx.listener(move |this, _: &bool, _, cx| this.toggle_network(row, &id2, cx)))
                                .mr_2(),
                        )
                        .child(div().truncate().child(n.name.clone()))
                        .child(badge(BadgeVariant::Outline, n.driver.clone()).ml_2())
                        .child(icon(Lucide::Check).ml_auto().opacity(if is_selected { 1. } else { 0. }))
                })
                .collect::<Vec<_>>();
            let content = dropdown_menu::content()
                .id(("networks-content", row))
                .w(px(420.))
                .p_0()
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.open = None;
                    this.closed_at = Some(std::time::Instant::now());
                    cx.notify();
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .border_b_1()
                        .border_color(color::border())
                        .child(icon(Lucide::Search).opacity(0.5))
                        .child(div().flex_1().child(Input::new(&self.search).h_9().appearance(false).text_sm())),
                )
                .when(available.is_empty(), |el| {
                    el.child(
                        div()
                            .py_6()
                            .text_center()
                            .text_sm()
                            .text_color(color::muted_foreground())
                            .child("No networks available on this server."),
                    )
                })
                .child(
                    div()
                        .id(("networks-list", row))
                        .flex()
                        .flex_col()
                        .p_1()
                        .max_h(px(240.))
                        .overflow_y_scroll()
                        .children(items),
                );
            dropdown_menu::popover_below(false, content)
        });

        let selected = available.iter().filter(|n| selected_ids.contains(&n.network_id)).map(|n| {
            badge(BadgeVariant::Secondary, n.name.clone())
        });
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().relative().w_full().child(trigger).children(menu))
            .when(count > 0, |el| el.child(div().flex().flex_wrap().gap_1p5().children(selected)))
            .into_any_element()
    }

    /// `ServiceRow`
    fn service_row(&self, row: usize, available: &[Network], isolated: bool, cx: &mut Context<Self>) -> Div {
        let s = &self.rows[row];
        let (attached, detached) = (s.attach_dokploy_network, s.detach_dokploy_network);
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(s.service_name.clone()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().text_xs().text_color(color::muted_foreground()).child("Detach dokploy-network"))
                            .child(switch::switch(
                                ("detach-dokploy-network", row),
                                detached,
                                attached && !isolated,
                                cx.listener(move |this, _, _, cx| {
                                    if let Some(r) = this.rows.get_mut(row) {
                                        r.detach_dokploy_network = !detached;
                                    }
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            .when(!isolated, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(div().text_sm().child("Attach to dokploy-network without a domain"))
                        .child(switch::switch(
                            ("attach-dokploy-network", row),
                            attached,
                            detached,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(r) = this.rows.get_mut(row) {
                                    r.attach_dokploy_network = !attached;
                                }
                                cx.notify();
                            }),
                        )),
                )
            })
            .child(self.network_picker(row, available, cx))
    }
}

impl Render for AssignComposeNetworks {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let isolated = self.query.read(cx).data().and_then(|d| d.isolated_deployment).unwrap_or(false);
        let available = self.available_networks(cx);
        let refresh = |id: &'static str, text: &'static str, loading: bool, cx: &mut Context<Self>| {
            Button::new(id)
                .variant(Variant::Outline)
                .size(Size::Sm)
                .loading(loading)
                .on_click(cx.listener(|this, _, _, cx| this.retry(cx)))
                .child(icon(Lucide::RefreshCw))
                .child(text)
        };

        let content: AnyElement = if self.services_error {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(alert_block(
                    AlertType::Error,
                    "Could not load the compose services. If this compose was just created from a template, it hasn't been cloned yet \u{2014} click Reload to clone the repository and read its services.",
                ))
                .child(div().flex().justify_end().child(refresh(
                    "reload-compose-services",
                    "Reload services",
                    self.refetching,
                    cx,
                )))
                .into_any_element()
        } else if self.services.is_none() {
            div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .py_10()
                .text_sm()
                .text_color(color::muted_foreground())
                .child("Loading services...")
                .child(icon(Lucide::LoaderCircle))
                .into_any_element()
        } else if self.rows.is_empty() {
            div()
                .py_6()
                .text_center()
                .text_sm()
                .text_color(color::muted_foreground())
                .child("No services found in this compose.")
                .into_any_element()
        } else {
            let dirty = self.rows != self.initial;
            let rows = (0..self.rows.len())
                .map(|i| self.service_row(i, &available, isolated, cx))
                .collect::<Vec<_>>();
            div()
                .flex()
                .flex_col()
                .gap_4()
                .children(rows)
                .child(
                    div().flex().justify_end().child(
                        Button::new("save-compose-networks")
                            .disabled(!dirty)
                            .loading(self.pending)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .child("Save"),
                    ),
                )
                .into_any_element()
        };

        form::card()
            .child(
                card::card_header()
                    .flex_row()
                    .flex_wrap()
                    .items_start()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_xl().font_weight(FontWeight::MEDIUM).child("Networks"))
                            .child(card::description(
                                "Attach Docker networks per service and detach it from dokploy-network. Takes effect on the next deploy.",
                            )),
                    )
                    .child(refresh("refresh-compose-services", "Refresh", self.refetching, cx)),
            )
            .child(card::card_content().flex().flex_col().gap_4().child(content))
    }
}
