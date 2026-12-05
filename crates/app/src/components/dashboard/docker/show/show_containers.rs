//! ≈ `components/dashboard/docker/show/show-containers.tsx` + `columns.tsx`.
//!
//! Pendente (van por WebSocket ou subida de ficheiros): View Logs, Browse Files e
//! Upload File amosan un aviso.

use std::time::Duration;

use dokploy_api::routers::docker;
use dokploy_api::schema::docker::Container;
use gpui_kit::component::button::{Button as KitButton, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::*;

use crate::components::dashboard::docker::cell;
use crate::components::dashboard::docker::terminal::docker_terminal_modal;
use crate::components::shared::{dialog_action, json_dialog};
use crate::components::ui::badge::{Variant as Badge, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::dashboard::docker::ui::select::{SelectOption, select};
use crate::components::dashboard::docker::ui::table::{self, Column, TableState, Width};
use crate::components::dashboard::docker::ui::card;
use crate::components::ui::input;
use crate::globals::color;
use crate::utils::api;

const CONTAINER_STATES: [&str; 7] = ["running", "exited", "paused", "restarting", "created", "removing", "dead"];

/// name, state, status, image, ports, actions
const COLUMNS: [Column; 6] = [
    Column::new("Name", Width::Flex(1.4)),
    Column::new("State", Width::Fixed(130.)),
    Column::new("Status", Width::Flex(1.)),
    Column::new("Image", Width::Flex(1.4)),
    Column::new("Ports", Width::Flex(1.2)),
    Column::plain("", Width::Fixed(64.)),
];

pub struct ShowContainers {
    server_id: Option<String>,
    data: Option<Vec<Container>>,
    refreshing: bool,
    name_filter: Entity<InputState>,
    state_filter: Option<String>,
    /// Columnas ocultas (índices de `COLUMNS`).
    hidden: [bool; 5],
    table: TableState,
    _input: Subscription,
    _poll: Task<()>,
}

impl ShowContainers {
    pub fn new(server_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name_filter = input::state("Filter by name...", window, cx);
        let _input = cx.subscribe_in(&name_filter, window, |this, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.table.page = 0;
                cx.notify();
            }
        });
        // `refetchInterval: 10_000`
        let poll = cx.spawn(async move |this, cx| {
            loop {
                if this.update(cx, |this, cx| this.load(cx)).is_err() {
                    break;
                }
                cx.background_executor().timer(Duration::from_secs(10)).await;
            }
        });
        Self {
            server_id,
            data: None,
            refreshing: false,
            name_filter,
            state_filter: None,
            hidden: [false; 5],
            table: TableState::new(None, 10),
            _input,
            _poll: poll,
        }
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        self.refreshing = true;
        let server = self.server_id.clone();
        let request = api::call(cx, move |c| async move { docker::get_containers(&c, server.as_deref()).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.refreshing = false;
                // Dokploy mantén os datos anteriores se a query falla.
                if let Ok(list) = result {
                    this.data = Some(list);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn rows(&self, cx: &App) -> Vec<Container> {
        let query = self.name_filter.read(cx).value().to_lowercase();
        let mut rows: Vec<Container> = self
            .data
            .iter()
            .flatten()
            .filter(|c| c.name.to_lowercase().contains(&query))
            .filter(|c| self.state_filter.as_ref().is_none_or(|s| &c.state == s))
            .cloned()
            .collect();
        self.table.sort(&mut rows, |col, a, b| match col {
            0 => a.name.cmp(&b.name),
            1 => a.state.cmp(&b.state),
            2 => a.status.cmp(&b.status),
            3 => a.image.cmp(&b.image),
            _ => a.ports.cmp(&b.ports),
        });
        rows
    }

    fn actions(&self, c: &Container, i: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let id = c.container_id.clone();
        let server = c.server_id.clone().or(self.server_id.clone());
        let this = cx.entity().downgrade();
        KitButton::new(("container-actions", i))
            .ghost()
            .icon(Lucide::Ellipsis)
            .dropdown_menu(move |menu, _, _| {
                let (id1, id2, id3, id4, id5, id6) = (id.clone(), id.clone(), id.clone(), id.clone(), id.clone(), id.clone());
                let (s2, s3, s4, s5, s6) = (server.clone(), server.clone(), server.clone(), server.clone(), server.clone());
                let this = this.clone();
                let pending = |label: &'static str| {
                    PopupMenuItem::new(label).on_click(move |_, window, cx| {
                        dialog_action::error(window, cx, label, "Not available yet in dokploy-desk (uses a WebSocket in Dokploy).")
                    })
                };
                menu.label("Actions")
                    .item(PopupMenuItem::new("Copy Container ID").on_click(move |_, window, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(id1.clone()));
                        dialog_action::success(window, cx, "Container ID copied to clipboard");
                    }))
                    .item(pending("View Logs"))
                    .item(PopupMenuItem::new("View Config").on_click(move |_, window, cx| {
                        let (id, s) = (id2.clone(), s2.clone());
                        let load = api::call(cx, move |c| async move { docker::get_config(&c, &id, s.as_deref()).await });
                        json_dialog::open(window, cx, "Container Config", "See in detail the config of this container", load);
                    }))
                    .item(PopupMenuItem::new("View Mounts").on_click(move |_, window, cx| {
                        let (id, s) = (id3.clone(), s3.clone());
                        let load = api::call(cx, move |c| async move { docker::get_config(&c, &id, s.as_deref()).await });
                        let load = async move { load.await.map(|v| v["Mounts"].clone()) };
                        json_dialog::open(window, cx, "Container Mounts", "Volumes and bind mounts of this container", load);
                    }))
                    .item(PopupMenuItem::new("View Networks").on_click(move |_, window, cx| {
                        let (id, s) = (id4.clone(), s4.clone());
                        let load = api::call(cx, move |c| async move { docker::get_config(&c, &id, s.as_deref()).await });
                        let load = async move { load.await.map(|v| v["NetworkSettings"]["Networks"].clone()) };
                        json_dialog::open(window, cx, "Container Networks", "Networks this container is attached to", load);
                    }))
                    .item(PopupMenuItem::new("Terminal").on_click(move |_, window, cx| {
                        docker_terminal_modal::open(id6.clone(), s6.clone(), None, window, cx)
                    }))
                    .item(pending("Browse Files"))
                    .item(pending("Upload File"))
                    .item(PopupMenuItem::new("Remove Container").on_click(move |_, window, cx| {
                        let (id, s, this) = (id5.clone(), s5.clone(), this.clone());
                        dialog_action::confirm(
                            window,
                            cx,
                            "Remove container",
                            "Are you sure you want to remove this container? This action cannot be undone.",
                            move |window, cx| {
                                let (id, s, this) = (id.clone(), s.clone(), this.clone());
                                let request = api::call(cx, move |c| async move {
                                    docker::remove_container(&c, &id, s.as_deref()).await
                                });
                                dialog_action::run(window, cx, request, "Container removed", "Error removing container", move |_, cx| {
                                    this.update(cx, |this, cx| this.load(cx)).ok();
                                });
                            },
                        );
                    }))
            })
    }
}

fn state_badge(state: &str) -> Div {
    let variant = match state {
        "running" => Badge::Default,
        "exited" | "dead" => Badge::Destructive,
        _ => Badge::Secondary,
    };
    badge(variant, state.to_string())
}

impl Render for ShowContainers {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.rows(cx);
        let len = rows.len();
        let range = self.table.range(len);
        let visible: Vec<usize> = (0..COLUMNS.len()).filter(|&i| i == 5 || !self.hidden[i]).collect();
        let columns: Vec<Column> = visible.iter().map(|&i| COLUMNS[i]).collect();

        let mut body: Vec<AnyElement> = Vec::new();
        for (i, c) in rows[range.clone()].iter().enumerate() {
            let cells: Vec<AnyElement> = visible
                .iter()
                .map(|&col| match col {
                    0 => cell::truncate(c.name.clone()).into_any_element(),
                    1 => state_badge(&c.state).into_any_element(),
                    2 => cell::truncate(c.status.clone()).into_any_element(),
                    3 => cell::truncate(c.image.to_lowercase()).into_any_element(),
                    4 => cell::truncate(c.ports.to_lowercase()).into_any_element(),
                    _ => self.actions(c, range.start + i, cx).into_any_element(),
                })
                .collect();
            body.push(table::row(("container", i), &columns, cells, i + 1 == range.len()).into_any_element());
        }

        let this = cx.entity().downgrade();
        let header = table::header(&columns, {
            let this = this.clone();
            let visible = visible.clone();
            move |i, _, cx| {
                let col = visible[*i];
                this.update(cx, |this, cx| {
                    this.table.toggle_sort(col);
                    cx.notify();
                })
                .ok();
            }
        });

        let mut state_options = vec![SelectOption::new("all", "All states")];
        state_options.extend(CONTAINER_STATES.iter().map(|s| SelectOption::new(*s, *s)));
        let hidden = self.hidden;

        let toolbar = div()
            .flex()
            .items_center()
            .gap_2()
            .child(input::input(&self.name_filter, px(384.)))
            .child(select(
                "state-filter",
                px(160.),
                state_options,
                self.state_filter.as_deref().unwrap_or("all"),
                {
                    let this = this.clone();
                    move |value, _, cx| {
                        this.update(cx, |this, cx| {
                            this.state_filter = (value.as_ref() != "all").then(|| value.to_string());
                            this.table.page = 0;
                            cx.notify();
                        })
                        .ok();
                    }
                },
            ))
            .child(div().flex_1())
            .child(
                Button::new("refresh")
                    .variant(Variant::Outline)
                    .size(Size::Icon)
                    .disabled(self.refreshing)
                    .on_click(cx.listener(|this, _, _, cx| this.load(cx)))
                    .child(icon(Lucide::RefreshCw)),
            )
            .child(
                KitButton::new("columns")
                    .outline()
                    .label("Columns")
                    .dropdown_caret(true)
                    .h_10()
                    .dropdown_menu(move |mut menu, _, _| {
                        for (i, name) in ["name", "state", "status", "image", "ports"].into_iter().enumerate() {
                            let this = this.clone();
                            menu = menu.item(PopupMenuItem::new(name).checked(!hidden[i]).on_click(move |_, _, cx| {
                                this.update(cx, |this, cx| {
                                    this.hidden[i] = !this.hidden[i];
                                    cx.notify();
                                })
                                .ok();
                            }));
                        }
                        menu
                    }),
            );

        let table_view = match &self.data {
            None => div()
                .flex()
                .items_center()
                .justify_center()
                .h(px(480.))
                .text_lg()
                .font_weight(FontWeight::MEDIUM)
                .text_color(color::muted_foreground())
                .child("Loading...")
                .into_any_element(),
            Some(list) if list.is_empty() => div()
                .flex()
                .items_center()
                .justify_center()
                .h(px(480.))
                .text_lg()
                .font_weight(FontWeight::MEDIUM)
                .text_color(color::muted_foreground())
                .child("No results.")
                .into_any_element(),
            Some(_) => {
                if body.is_empty() {
                    body.push(table::message_row("No results.").into_any_element());
                }
                table::table(header, body).into_any_element()
            }
        };

        // Dokploy amosa sempre Previous/Next cando hai datos.
        let page = self.table.page;
        let pages = self.table.page_count(len);
        let pager = (len > 0).then(|| {
            div()
                .flex()
                .justify_end()
                .gap_2()
                .py_4()
                .child(
                    Button::new("prev")
                        .variant(Variant::Outline)
                        .size(Size::Sm)
                        .disabled(page == 0)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.table.page = this.table.page.saturating_sub(1);
                            cx.notify();
                        }))
                        .child("Previous"),
                )
                .child(
                    Button::new("next")
                        .variant(Variant::Outline)
                        .size(Size::Sm)
                        .disabled(page + 1 >= pages)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.table.page += 1;
                            cx.notify();
                        }))
                        .child("Next"),
                )
        });

        card::outer().child(
            card::inner()
                .child(card::header(
                    card::title(Lucide::Container, "Docker Containers"),
                    card::description("See all the containers of your dokploy server"),
                    None,
                ))
                .child(
                    card::content()
                        .gap_2()
                        .pb_20()
                        .child(toolbar)
                        .child(table_view)
                        .children(pager),
                ),
        )
    }
}
