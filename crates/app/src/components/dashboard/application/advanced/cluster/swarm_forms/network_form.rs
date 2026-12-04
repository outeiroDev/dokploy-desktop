//! ≈ `swarm-forms/network-form.tsx` (`networkSwarm`: `[{ Target, Aliases, DriverOpts }]`).

use gpui_kit::component::input::InputState;
use gpui_kit::*;
use serde_json::{Map, Value};

use super::{KvRows, actions, add_button, save};
use crate::components::dashboard::application::advanced::ServiceData;
use crate::components::dashboard::application::advanced::form::{self, OnError};
use crate::components::ui::button::{Button, Size, Variant};
use crate::globals::{color, radius};

struct NetworkRow {
    target: Entity<InputState>,
    aliases: Entity<InputState>,
    driver_opts: KvRows,
}

pub struct NetworkForm {
    service: Entity<ServiceData>,
    networks: Vec<NetworkRow>,
    pending: bool,
}

impl NetworkForm {
    pub fn new(service: Entity<ServiceData>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            service,
            networks: Vec::new(),
            pending: false,
        };
        let current = this.service.read(cx).field("networkSwarm").cloned();
        if let Some(Value::Array(networks)) = current {
            for n in &networks {
                let target = n.get("Target").and_then(Value::as_str).unwrap_or_default();
                let aliases = n
                    .get("Aliases")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "))
                    .unwrap_or_default();
                this.push(target, &aliases, n.get("DriverOpts"), window, cx);
            }
        }
        this
    }

    fn push(&mut self, target: &str, aliases: &str, opts: Option<&Value>, window: &mut Window, cx: &mut Context<Self>) {
        let t = form::input_state("my-network", window, cx);
        let a = form::input_state("alias1, alias2, alias3", window, cx);
        form::set(&t, target.to_string(), window, cx);
        form::set(&a, aliases.to_string(), window, cx);
        let mut driver_opts = KvRows::new(("com.docker.network.driver.mtu", "1500"));
        driver_opts.reset_from(opts, window, cx);
        self.networks.push(NetworkRow {
            target: t,
            aliases: a,
            driver_opts,
        });
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let networks: Vec<Value> = self
            .networks
            .iter()
            .filter_map(|n| {
                let target = form::value(&n.target, cx);
                if target.is_empty() {
                    return None;
                }
                let mut object = Map::new();
                object.insert("Target".into(), target.into());
                let aliases = form::value(&n.aliases, cx);
                if !aliases.is_empty() {
                    let list: Vec<Value> = aliases.split(',').map(|a| Value::String(a.trim().into())).collect();
                    object.insert("Aliases".into(), list.into());
                }
                let opts: Map<String, Value> = n
                    .driver_opts
                    .values(cx)
                    .into_iter()
                    .filter(|(k, _)| !k.trim().is_empty())
                    .map(|(k, v)| (k.trim().to_string(), Value::String(v)))
                    .collect();
                if !opts.is_empty() {
                    object.insert("DriverOpts".into(), Value::Object(opts));
                }
                Some(Value::Object(object))
            })
            .collect();
        // "If no networks, send null to clear the database"
        let value = if networks.is_empty() { Value::Null } else { Value::Array(networks) };
        self.pending = true;
        cx.notify();
        save(
            &self.service,
            "networkSwarm",
            value,
            ("Network configuration updated successfully", OnError::Toast("Error updating network configuration")),
            window,
            cx,
            |this, _| this.pending = false,
        );
    }

    fn network_card(&self, ix: usize, n: &NetworkRow, cx: &Context<Self>) -> Div {
        let opts = n.driver_opts.rows.iter().enumerate().map(|(opt_ix, (k, v))| {
            div()
                .flex()
                .flex_wrap()
                .items_end()
                .gap_2()
                .child(div().flex_1().min_w(px(140.)).child(form::input(k)))
                .child(div().flex_1().min_w(px(100.)).child(form::input(v)))
                .child(
                    Button::new(("opt-remove", ix * 1000 + opt_ix))
                        .variant(Variant::Ghost)
                        .size(Size::Sm)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(n) = this.networks.get_mut(ix)
                                && opt_ix < n.driver_opts.rows.len()
                            {
                                n.driver_opts.rows.remove(opt_ix);
                            }
                            cx.notify();
                        }))
                        .child("Remove"),
                )
        });
        div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded(radius::sm())
            .border_1()
            .border_color(color::border())
            .child(form::item(
                Some(form::label("Network Name").into_any_element()),
                form::input(&n.target),
                Some("The name of the network to attach to"),
                None,
            ))
            .child(form::item(
                Some(form::label("Aliases (optional)").into_any_element()),
                form::input(&n.aliases),
                Some("Comma-separated list of network aliases"),
                None,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(form::label("Driver options (optional)"))
                    .child(form::description(
                        "e.g. com.docker.network.driver.mtu, com.docker.network.driver.host_binding",
                    ))
                    .children(opts)
                    .child(div().child(add_button(("opt-add", ix), "Add driver option").on_click(cx.listener(
                        move |this, _, window, cx| {
                            if let Some(n) = this.networks.get_mut(ix) {
                                n.driver_opts.push("", "", window, cx);
                            }
                            cx.notify();
                        },
                    )))),
            )
            .child(
                div().child(
                    Button::new(("network-remove", ix))
                        .variant(Variant::Destructive)
                        .size(Size::Sm)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if ix < this.networks.len() {
                                this.networks.remove(ix);
                            }
                            cx.notify();
                        }))
                        .child("Remove Network"),
                ),
            )
    }
}

impl Render for NetworkForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cards: Vec<Div> = self.networks.iter().enumerate().map(|(ix, n)| self.network_card(ix, n, cx)).collect();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(form::label("Networks"))
                    .child(form::description("Configure network attachments for your service"))
                    .child(
                        div().flex().flex_col().gap_2().mt_2().children(cards).child(div().child(
                            add_button("network-add", "Add Network").on_click(cx.listener(|this, _, window, cx| {
                                this.push("", "", None, window, cx);
                                cx.notify();
                            })),
                        )),
                    ),
            )
            .child(actions(
                "Save Networks",
                self.pending,
                cx,
                |this: &mut Self, _, _| this.networks.clear(),
                |this, window, cx| this.submit(window, cx),
            ))
    }
}
