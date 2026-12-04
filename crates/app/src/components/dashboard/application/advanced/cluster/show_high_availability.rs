//! ≈ `advanced/cluster/show-high-availability.tsx`: activar alta dispoñibilidade
//! (≥2 réplicas repartidas), comprobacións, estado das réplicas e "Rebalance".

use std::time::Duration;

use dokploy_api::routers::application;
use dokploy_api::schema::high_availability::{HighAvailabilityReplicas, HighAvailabilityStatus};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::advanced::form::{self, OnError};
use crate::components::dashboard::application::advanced::{ServiceData, reload};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, switch};
use crate::globals::{color, radius};
use crate::utils::api;

pub struct ShowHighAvailability {
    service: Entity<ServiceData>,
    status: Option<HighAvailabilityStatus>,
    replicas: Option<HighAvailabilityReplicas>,
    workers_only_draft: Option<bool>,
    pending: bool,
    rebalancing: bool,
    _observe: Subscription,
    _status: Option<Task<()>>,
    _poll: Task<()>,
}

impl ShowHighAvailability {
    pub fn new(service: Entity<ServiceData>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // "The settings forms on this page only refresh application.one, so follow it
        // to re-run the checks after a health check, port or mount changes."
        let observe = cx.observe_in(&service, window, |this, _, _, cx| this.load_status(cx));
        // `refetchInterval: 10_000` das réplicas (só con HA activada).
        let poll = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(10)).await;
                let Ok(()) = this.update(cx, |this, cx| {
                    if this.status.as_ref().is_some_and(|s| s.enabled) {
                        this.load_replicas(cx);
                    }
                }) else {
                    break;
                };
            }
        });
        let mut this = Self {
            service,
            status: None,
            replicas: None,
            workers_only_draft: None,
            pending: false,
            rebalancing: false,
            _observe: observe,
            _status: None,
            _poll: poll,
        };
        this.load_status(cx);
        this
    }

    fn id(&self, cx: &App) -> String {
        self.service.read(cx).id.clone()
    }

    fn load_status(&mut self, cx: &mut Context<Self>) {
        let (id, draft) = (self.id(cx), self.workers_only_draft);
        let request = api::call(cx, move |c| async move { application::high_availability_status(&c, &id, draft).await });
        self._status = Some(cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                // `placeholderData: (previous) => previous`: se falla queda o anterior.
                if let Ok(status) = result {
                    let enabled = status.enabled;
                    this.status = Some(status);
                    if enabled && this.replicas.is_none() {
                        this.load_replicas(cx);
                    }
                }
                cx.notify();
            })
            .ok();
        }));
    }

    fn load_replicas(&mut self, cx: &mut Context<Self>) {
        let id = self.id(cx);
        let request = api::call(cx, move |c| async move { application::high_availability_replicas(&c, &id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                if let Ok(r) = result {
                    this.replicas = Some(r);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn workers_only(&self) -> bool {
        self.workers_only_draft
            .or(self.status.as_ref().map(|s| s.workers_only))
            .unwrap_or(false)
    }

    fn save(&mut self, enabled: bool, workers_only: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.pending = true;
        cx.notify();
        let id = self.id(cx);
        let request = api::call(cx, move |c| async move {
            application::set_high_availability(&c, &id, enabled, workers_only).await
        });
        let success = if enabled {
            "High availability saved. Redeploy to apply it."
        } else {
            "High availability disabled. Redeploy to apply it."
        };
        form::mutate(request, success, OnError::Message, window, cx, |this, ok, _, cx| {
            this.pending = false;
            if ok {
                this.workers_only_draft = None;
                // `reload` dispara `load_status` vía `observe`.
                reload(&this.service, cx);
            }
        });
    }

    fn rebalance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.rebalancing = true;
        cx.notify();
        let id = self.id(cx);
        let request = api::call(cx, move |c| async move { application::rebalance_high_availability(&c, &id).await });
        form::mutate(
            request,
            "Rebalancing replicas, one at a time.",
            OnError::Message,
            window,
            cx,
            |this, ok, _, cx| {
                this.rebalancing = false;
                if ok {
                    this.load_replicas(cx);
                }
            },
        );
    }

    fn on_workers_only_change(&mut self, checked: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.status.as_ref().is_some_and(|s| s.enabled) {
            self.save(true, checked, window, cx);
            return;
        }
        self.workers_only_draft = Some(checked);
        self.load_status(cx);
        cx.notify();
    }
}

/// `Loading`: `flex items-center gap-2 text-sm text-muted-foreground` + spinner.
fn loading(label: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .text_sm()
        .text_color(color::muted_foreground())
        .child(form::spinner(px(16.)))
        .child(label)
}

impl Render for ShowHighAvailability {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let workers_only = self.workers_only();
        let status = self.status.clone();

        let action = status.as_ref().map(|s| {
            if s.enabled {
                Button::new("ha-disable")
                    .variant(Variant::Secondary)
                    .loading(self.pending)
                    .on_click(cx.listener(|this, _, window, cx| this.save(false, false, window, cx)))
                    .child("Disable")
            } else {
                Button::new("ha-enable")
                    .loading(self.pending)
                    .disabled(!s.can_enable)
                    .on_click(cx.listener(move |this, _, window, cx| this.save(true, workers_only, window, cx)))
                    .child("Enable")
            }
        });

        let title = div()
            .flex()
            .items_center()
            .gap_2()
            .text_xl()
            .font_weight(FontWeight::MEDIUM)
            .child("High Availability")
            .when_some(status.as_ref(), |el, s| {
                el.child(if s.enabled {
                    badge(BadgeVariant::Default, "Enabled")
                } else {
                    badge(BadgeVariant::Secondary, "Disabled")
                })
            });

        let toggle_disabled = status.is_none() || self.pending;
        let workers_row = div()
            .flex()
            .items_start()
            .justify_between()
            .gap_4()
            .p_3()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(form::label("Run replicas only on worker nodes"))
                    .child(div().text_sm().text_color(color::muted_foreground()).child(
                        "All traffic enters through Traefik on the manager. Keeping replicas off the manager leaves its CPU and network for routing. Needs at least 2 workers.",
                    )),
            )
            .child(switch::switch(
                "ha-workers-only",
                workers_only,
                toggle_disabled,
                cx.listener(move |this, _, window, cx| this.on_workers_only_change(!workers_only, window, cx)),
            ));

        let checks = match &status {
            Some(s) => div()
                .flex()
                .flex_col()
                .gap_2()
                .children(s.checks.iter().map(|check| {
                    div()
                        .flex()
                        .items_start()
                        .gap_2()
                        .text_sm()
                        .child(
                            div().mt_0p5().flex_shrink_0().child(if check.ok {
                                icon(Lucide::CircleCheck).text_color(color::green_500())
                            } else {
                                icon(Lucide::CircleX).text_color(color::red_500())
                            }),
                        )
                        .child(
                            div()
                                .when(check.ok, |el| el.text_color(color::muted_foreground()))
                                .child(check.message.clone()),
                        )
                }))
                .into_any_element(),
            None => loading("Checking requirements...").into_any_element(),
        };

        let replicas_box = status.as_ref().filter(|s| s.enabled).map(|s| {
            let content = match &self.replicas {
                Some(r) => {
                    let health = &r.health;
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(format!("{}/{} replicas running", health.running, s.replicas)),
                                )
                                .child(if health.degraded.is_some() {
                                    badge(BadgeVariant::Destructive, "Degraded")
                                } else {
                                    badge(BadgeVariant::Default, "Healthy")
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .text_sm()
                                .text_color(color::muted_foreground())
                                .children(r.tasks.iter().map(|t| {
                                    div()
                                        .flex()
                                        .justify_between()
                                        .child(t.node.clone())
                                        .child(t.state.clone())
                                })),
                        )
                        .when_some(health.degraded.clone(), |el, degraded| {
                            el.child(alert_block(
                                AlertType::Warning,
                                div().flex().flex_col().gap_2().child(degraded).when(health.can_rebalance, |el| {
                                    el.child(
                                        div().child(
                                            Button::new("ha-rebalance")
                                                .size(Size::Sm)
                                                .variant(Variant::Secondary)
                                                .loading(self.rebalancing)
                                                .on_click(cx.listener(|this, _, window, cx| this.rebalance(window, cx)))
                                                .child("Rebalance"),
                                        ),
                                    )
                                }),
                            ))
                        })
                        .into_any_element()
                }
                None => loading("Loading replicas...").into_any_element(),
            };
            div()
                .flex()
                .flex_col()
                .gap_3()
                .p_3()
                .rounded(radius::lg())
                .border_1()
                .border_color(color::border())
                .child(content)
                .child(div().text_xs().text_color(color::muted_foreground()).child(
                    "Protects against an application or worker node going down. Traefik runs on the manager node, so if the manager goes down, traffic stops.",
                ))
        });

        form::card()
            .child(
                card::card_header()
                    .flex_row()
                    .justify_between()
                    .gap_4()
                    .child(
                        div().flex().flex_col().gap_1p5().child(title).child(card::description(
                            "Run at least 2 replicas spread across swarm nodes, with rolling updates and automatic rollback. For stateless applications only.",
                        )),
                    )
                    .children(action),
            )
            .child(
                card::card_content()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(workers_row)
                    .child(checks)
                    .children(replicas_box),
            )
    }
}
