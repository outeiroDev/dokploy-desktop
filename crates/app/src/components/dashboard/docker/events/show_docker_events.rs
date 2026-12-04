//! ≈ `components/dashboard/docker/events/show-docker-events.tsx` (`docker events`).
//!
//! Pendente: o campo "Go to" da paxinación (hai Previous/Next).

use chrono::{Local, TimeZone};
use dokploy_api::routers::docker;
use dokploy_api::schema::docker::DockerEvent;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::docker::cell;
use crate::components::ui::badge::{Variant as Badge, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::dashboard::docker::ui::select::{SelectOption, select};
use crate::components::dashboard::docker::ui::table::{self, Column, TableState, Width};
use crate::components::dashboard::docker::ui::card;
use crate::components::ui::input;
use crate::globals::color;
use crate::utils::api;

const RANGE_OPTIONS: [(u32, &str); 5] = [
    (5, "Last 5 minutes"),
    (15, "Last 15 minutes"),
    (60, "Last hour"),
    (360, "Last 6 hours"),
    (1440, "Last 24 hours"),
];

const COLUMNS: [Column; 5] = [
    Column::new("Time", Width::Fixed(120.)),
    Column::new("Type", Width::Fixed(130.)),
    Column::new("Action", Width::Fixed(150.)),
    Column::new("Resource", Width::Flex(1.)),
    Column::plain("Attributes", Width::Flex(1.6)),
];

fn type_variant(kind: Option<&str>) -> Badge {
    match kind {
        Some("container" | "service") => Badge::Blue,
        Some("image") => Badge::Green,
        Some("volume") => Badge::Yellow,
        Some("network" | "node") => Badge::Orange,
        _ => Badge::Blank,
    }
}

fn action_variant(action: Option<&str>) -> Badge {
    match action {
        Some("create" | "start" | "pull" | "connect") => Badge::Green,
        Some("die" | "destroy" | "kill" | "stop" | "remove" | "disconnect") => Badge::Red,
        Some("pause" | "unpause") => Badge::Yellow,
        _ => Badge::Blank,
    }
}

/// `getResource`: `Actor.Attributes.name ?? Actor.ID ?? "-"`.
fn resource(e: &DockerEvent) -> String {
    e.actor
        .as_ref()
        .and_then(|a| a.attributes.get("name").cloned().or(a.id.clone()))
        .unwrap_or_else(|| "-".into())
}

/// `getAttributesText`: `clave=valor` (sen `name`).
fn attributes(e: &DockerEvent) -> String {
    let text = e
        .actor
        .as_ref()
        .map(|a| {
            a.attributes
                .iter()
                .filter(|(k, _)| k.as_str() != "name")
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default();
    if text.is_empty() { "-".into() } else { text }
}

pub struct ShowDockerEvents {
    server_id: Option<String>,
    minutes: u32,
    events: Option<Vec<DockerEvent>>,
    error: Option<SharedString>,
    refreshing: bool,
    search: Entity<InputState>,
    table: TableState,
    _input: Subscription,
}

impl ShowDockerEvents {
    pub fn new(server_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = input::state("Filter by type, action or name...", window, cx);
        let _input = cx.subscribe_in(&search, window, |this, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.table.page = 0;
                cx.notify();
            }
        });
        let mut this = Self {
            server_id,
            minutes: 15,
            events: None,
            error: None,
            refreshing: false,
            search,
            table: TableState::new(Some((0, true)), 15),
            _input,
        };
        this.load(cx);
        this
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        self.refreshing = true;
        let (server, minutes) = (self.server_id.clone(), self.minutes);
        let request = api::call(cx, move |c| async move { docker::get_events(&c, server.as_deref(), minutes).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.refreshing = false;
                match result {
                    Ok(data) => {
                        this.events = Some(data.events);
                        this.error = None;
                    }
                    Err(err) => {
                        this.events.get_or_insert_default();
                        this.error = Some(format!("{err:#}").into());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
}

impl Render for ShowDockerEvents {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let q = self.search.read(cx).value().to_lowercase();
        let mut rows: Vec<DockerEvent> = self
            .events
            .iter()
            .flatten()
            .filter(|e| {
                q.trim().is_empty()
                    || e.kind.as_deref().unwrap_or("").to_lowercase().contains(&q)
                    || e.action.as_deref().unwrap_or("").to_lowercase().contains(&q)
                    || resource(e).to_lowercase().contains(&q)
            })
            .cloned()
            .collect();
        self.table.sort(&mut rows, |col, a, b| match col {
            0 => a.time.cmp(&b.time),
            1 => a.kind.cmp(&b.kind),
            2 => a.action.cmp(&b.action),
            _ => resource(a).cmp(&resource(b)),
        });
        let len = rows.len();
        let range = self.table.range(len);
        let count = range.len();

        let body: Vec<AnyElement> = if self.events.is_none() {
            vec![table::message_row("Loading events...").into_any_element()]
        } else if rows.is_empty() {
            vec![table::message_row("No events found in the selected time range.").into_any_element()]
        } else {
            rows[range]
                .iter()
                .enumerate()
                .map(|(i, e)| {
                    let time = e
                        .time
                        .and_then(|t| Local.timestamp_opt(t, 0).single())
                        .map_or("-".to_string(), |t| t.format("%H:%M:%S").to_string());
                    table::row(
                        ("event", i),
                        &COLUMNS,
                        vec![
                            cell::small(time).into_any_element(),
                            badge(type_variant(e.kind.as_deref()), e.kind.clone().unwrap_or("unknown".into()))
                                .into_any_element(),
                            badge(action_variant(e.action.as_deref()), e.action.clone().unwrap_or("-".into()))
                                .into_any_element(),
                            cell::mono(resource(e), cx).text_color(color::foreground()).into_any_element(),
                            cell::small(attributes(e)).into_any_element(),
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
        let options = RANGE_OPTIONS
            .iter()
            .map(|(v, l)| SelectOption::new(v.to_string(), *l))
            .collect();

        let refresh = Button::new("events-refresh")
            .variant(Variant::Outline)
            .size(Size::Sm)
            .disabled(self.refreshing)
            .on_click(cx.listener(|this, _, _, cx| this.load(cx)))
            .child(icon(Lucide::RefreshCw).mr_1())
            .child("Refresh");

        card::outer().child(
            card::inner()
                .child(card::header(
                    card::title(Lucide::Activity, "Docker Events"),
                    card::description("Events reported by the Docker daemon, equivalent to running \"docker events\"."),
                    Some(refresh.into_any_element()),
                ))
                .child(
                    card::content()
                        .when_some(self.error.clone(), |el, err| {
                            el.child(div().text_sm().text_color(color::destructive()).child(err))
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(input::input(&self.search, px(320.)))
                                .child(select(
                                    "events-range",
                                    px(180.),
                                    options,
                                    &self.minutes.to_string(),
                                    {
                                        let this = this.clone();
                                        move |value, _, cx| {
                                            let minutes = value.parse().unwrap_or(15);
                                            this.update(cx, |this, cx| {
                                                this.minutes = minutes;
                                                this.load(cx);
                                            })
                                            .ok();
                                        }
                                    },
                                )),
                        )
                        .child(table::table(header, body))
                        .children(table::pagination("events", self.table, len, move |page, _, cx| {
                            this.update(cx, |this, cx| {
                                this.table.page = *page;
                                cx.notify();
                            })
                            .ok();
                        })),
                ),
        )
    }
}
