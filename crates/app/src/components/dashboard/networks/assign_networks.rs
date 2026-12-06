//! ≈ `components/dashboard/networks/assign-networks.tsx`: tarxeta "Networks" da pestana
//! Advanced de application e das bases de datos (redes extra e `dokploy-network`).
//!
//! `useServiceNetworks` é o [`ServiceData`] compartido da pestana: `<tipo>.one` e
//! `<tipo>.update` valen para todos os tipos.

use dokploy_api::routers::{domain, network};
use dokploy_api::schema::ServiceKind;
use dokploy_api::schema::docker::Network;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Map, Value};

use crate::components::dashboard::application::advanced::{self as advanced, ServiceData};
use crate::components::dashboard::networks::network_picker::{self, NetworkPicker};
use crate::components::dashboard::shared::layout;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::dialog_action;
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::Button;
use crate::components::ui::{card, form, sonner, switch};
use crate::globals::{color, radius};
use crate::utils::api;

pub struct AssignNetworks {
    service: Entity<ServiceData>,
    /// `network.all({ serverId })` (`enabled: service !== undefined`).
    networks: Option<Vec<Network>>,
    /// `domain.byApplicationId` (só application).
    has_domains: bool,
    selected: Vec<String>,
    detached: bool,
    /// `networkIds` e `detachDokployNetwork` do servizo co que se fixo o último reset.
    saved: Option<(Vec<String>, bool)>,
    picker: NetworkPicker,
    pending: bool,
    _subs: Vec<Subscription>,
}

impl AssignNetworks {
    pub fn new(service: Entity<ServiceData>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (picker, search_sub) = NetworkPicker::new(window, cx);
        let subs = vec![cx.observe(&service, |this, _, cx| this.sync(cx)), search_sub];
        let (kind, id) = {
            let s = service.read(cx);
            (s.kind, s.id.clone())
        };
        if kind == ServiceKind::Application {
            let request = api::call(cx, move |c| async move { domain::by_application_id(&c, &id).await });
            cx.spawn(async move |this, cx| {
                let domains = request.await.unwrap_or_default();
                this.update(cx, |this, cx| {
                    this.has_domains = !domains.is_empty();
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        let mut this = Self {
            service,
            networks: None,
            has_domains: false,
            selected: Vec::new(),
            detached: false,
            saved: None,
            picker,
            pending: false,
            _subs: subs,
        };
        this.sync(cx);
        this
    }

    /// `networkIds` e `detachDokployNetwork` gardados (`?? []`, `?? false`).
    fn saved_values(&self, cx: &App) -> Option<(Vec<String>, bool)> {
        let s = self.service.read(cx);
        s.data.as_ref()?;
        let ids = s
            .field("networkIds")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default();
        let detached = s.field("detachDokployNetwork").and_then(Value::as_bool).unwrap_or(false);
        Some((ids, detached))
    }

    /// Carga as redes do servidor do servizo e fai o `useEffect` que copia os valores gardados.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let Some(saved) = self.saved_values(cx) else { return };
        if self.networks.is_none() {
            self.networks = Some(Vec::new());
            let server_id = self.service.read(cx).field("serverId").and_then(Value::as_str).map(str::to_string);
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
        if self.saved.as_ref() == Some(&saved) {
            return;
        }
        (self.selected, self.detached) = saved.clone();
        self.saved = Some(saved);
        cx.notify();
    }

    fn is_dirty(&self) -> bool {
        let (ids, detached) = self.saved.clone().unwrap_or_default();
        self.selected.len() != ids.len() || self.selected.iter().any(|id| !ids.contains(id)) || self.detached != detached
    }

    fn toggle(&mut self, _row: usize, network_id: &str, cx: &mut Context<Self>) {
        if let Some(pos) = self.selected.iter().position(|id| id == network_id) {
            self.selected.remove(pos);
        } else {
            self.selected.push(network_id.to_string());
        }
        cx.notify();
    }

    fn on_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let mut fields = Map::new();
        fields.insert("networkIds".into(), self.selected.clone().into());
        fields.insert("detachDokployNetwork".into(), self.detached.into());
        let request = advanced::update_service(&self.service, fields, cx);
        self.pending = true;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Networks updated. Redeploy the service to apply them.", None, cx);
                        advanced::reload(&this.service, cx);
                    }
                    Err(err) => {
                        dialog_action::error(window, cx, "Error updating networks", api::error_message(&err));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for AssignNetworks {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let available: Vec<Network> =
            self.networks.iter().flatten().filter(|n| n.driver == "overlay").cloned().collect();
        let detached = self.detached;

        let detach_row = div()
            .flex()
            .flex_row()
            .items_start()
            .justify_between()
            .gap_3()
            .p_4()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .pr_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child("Detach from dokploy-network"))
                            .child(badge(BadgeVariant::Secondary, "dokploy-network")),
                    )
                    .child(form::description(
                        "By default the service joins the shared dokploy-network. Detach it to keep it reachable only through the networks you attach below.",
                    )),
            )
            .child(switch::switch(
                "detach-dokploy-network",
                detached,
                false,
                cx.listener(move |this, _, _, cx| {
                    this.detached = !detached;
                    cx.notify();
                }),
            ));

        let picker = self
            .picker
            .render(
                0,
                &available,
                &self.selected,
                network_picker::Options {
                    empty: "No overlay networks on this server.",
                    not_found: Some("No networks found."),
                    removable: true,
                },
                |this| &mut this.picker,
                Self::toggle,
                cx,
            )
            .gap_4();

        layout::card()
            .child(
                card::card_header()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_xl().font_weight(FontWeight::MEDIUM).child("Networks"))
                            .child(card::description(
                                "Attach additional Docker networks to this service so it can reach services on those networks. Takes effect on the next deploy.",
                            )),
                    ),
            )
            .child(
                card::card_content()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(detach_row)
                    .when(detached && self.has_domains, |el| {
                        el.child(alert_block(
                            AlertType::Warning,
                            "Warning: this service has domains. Detaching it from dokploy-network will break Traefik routing, and its domains will stop working.",
                        ))
                    })
                    .when(detached && !self.has_domains && self.selected.is_empty(), |el| {
                        el.child(alert_block(
                            AlertType::Warning,
                            "This service is detached from dokploy-network but has no other network attached. It would be unreachable, so dokploy-network will be kept until you attach a network below.",
                        ))
                    })
                    .child(picker)
                    .child(
                        div().flex().justify_end().child(
                            Button::new("save-networks")
                                .disabled(!self.is_dirty())
                                .loading(self.pending)
                                .on_click(cx.listener(|this, _, window, cx| this.on_save(window, cx)))
                                .child("Save"),
                        ),
                    ),
            )
    }
}
