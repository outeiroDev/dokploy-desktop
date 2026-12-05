//! ≈ `components/dashboard/docker/volumes/show-volumes.tsx`
//!
//! Pendente: o explorador de ficheiros do volume (`FilesExplorerModal`).

use std::collections::HashMap;

use dokploy_api::routers::docker_volume;
use dokploy_api::schema::docker::Volume;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;

use crate::components::dashboard::docker::cell;
use crate::components::shared::{dialog_action, json_dialog};
use crate::components::ui::badge::{Variant as Badge, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon, trash_2};
use crate::components::ui::table::{self, Column, TableState, Width, parse_size};
use crate::components::ui::card;
use crate::components::ui::input;
use crate::globals::color;
use crate::utils::api;

const COLUMNS: [Column; 6] = [
    Column::new("Name", Width::Flex(1.6)),
    Column::new("Driver", Width::Fixed(110.)),
    Column::new("Scope", Width::Fixed(100.)),
    Column::new("Size", Width::Fixed(110.)),
    Column::new("Mountpoint", Width::Flex(1.8)),
    Column::plain("Actions", Width::Fixed(150.)).right(),
];

pub struct ShowVolumes {
    server_id: Option<String>,
    volumes: Option<Vec<Volume>>,
    /// `getVolumesSize` (nome → tamaño); `None` mentres carga.
    sizes: Option<HashMap<String, String>>,
    search: Entity<InputState>,
    table: TableState,
    _input: Subscription,
}

impl ShowVolumes {
    pub fn new(server_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = input::state("Search by name...", window, cx);
        let _input = cx.subscribe_in(&search, window, |this, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.table.page = 0;
                cx.notify();
            }
        });
        let mut this = Self {
            server_id,
            volumes: None,
            sizes: None,
            search,
            table: TableState::new(Some((0, false)), 10),
            _input,
        };
        this.load(cx);
        this
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let server = self.server_id.clone();
        let s2 = server.clone();
        let volumes = api::call(cx, move |c| async move { docker_volume::get_volumes(&c, server.as_deref()).await });
        let sizes = api::call(cx, move |c| async move { docker_volume::get_volumes_size(&c, s2.as_deref()).await });
        cx.spawn(async move |this, cx| {
            let list = volumes.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                this.volumes = Some(list);
                cx.notify();
            })
            .ok();
            let sizes = sizes.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                this.sizes = Some(
                    sizes
                        .into_iter()
                        .filter_map(|s| Some((s.name, s.size?)))
                        .collect(),
                );
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn size_of(&self, name: &str) -> Option<&String> {
        self.sizes.as_ref()?.get(name)
    }
}

impl Render for ShowVolumes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.volumes {
            None => card::loading(px(400.)).into_any_element(),
            Some(list) if list.is_empty() => card::empty(
                Lucide::HardDrive,
                "No volumes found",
                "Docker volumes created on this server will appear here.",
                px(400.),
            )
            .into_any_element(),
            Some(list) => {
                let q = self.search.read(cx).value().to_lowercase();
                let mut rows: Vec<Volume> = list
                    .iter()
                    .filter(|v| q.trim().is_empty() || v.name.to_lowercase().contains(&q))
                    .cloned()
                    .collect();
                let sizes = self.sizes.clone().unwrap_or_default();
                let size = |v: &Volume| sizes.get(&v.name).map_or(-1., |s| parse_size(s));
                self.table.sort(&mut rows, |col, a, b| match col {
                    0 => a.name.cmp(&b.name),
                    1 => a.driver.cmp(&b.driver),
                    2 => a.scope.cmp(&b.scope),
                    3 => size(a).total_cmp(&size(b)),
                    _ => a.mountpoint.cmp(&b.mountpoint),
                });
                let len = rows.len();
                let range = self.table.range(len);
                let count = range.len();
                let loading_sizes = self.sizes.is_none();
                let body: Vec<AnyElement> = if rows.is_empty() {
                    vec![table::message_row("No volumes match your filters.").into_any_element()]
                } else {
                    rows[range]
                        .iter()
                        .enumerate()
                        .map(|(i, v)| {
                            let (n1, n2) = (v.name.clone(), v.name.clone());
                            let server = self.server_id.clone();
                            let size_cell = if loading_sizes {
                                icon(Lucide::LoaderCircle)
                                    .size_3p5()
                                    .text_color(color::muted_foreground())
                                    .into_any_element()
                            } else {
                                cell::muted(self.size_of(&v.name).cloned().unwrap_or_else(|| "-".into())).into_any_element()
                            };
                            let actions = div()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap_3()
                                .child(
                                    Button::new(("volume-files", i))
                                        .variant(Variant::Ghost)
                                        .size(Size::IconSm)
                                        .on_click(|_, window, cx| {
                                            dialog_action::error(
                                                window,
                                                cx,
                                                "Browse volume files",
                                                "Not available yet in dokploy-desk.",
                                            )
                                        })
                                        .child(icon(Lucide::FolderOpen)),
                                )
                                .child(
                                    Button::new(("volume-config", i))
                                        .variant(Variant::Ghost)
                                        .size(Size::IconSm)
                                        .on_click(move |_, window, cx| {
                                            let (n, s) = (n1.clone(), server.clone());
                                            let desc = format!("docker volume inspect output for \"{n}\"");
                                            let load = api::call(cx, move |c| async move {
                                                docker_volume::get_volume_config(&c, &n, s.as_deref()).await
                                            });
                                            json_dialog::open(window, cx, "Volume Config", desc, load);
                                        })
                                        .child(icon(Lucide::Eye)),
                                )
                                .child(
                                    Button::new(("volume-delete", i))
                                        .variant(Variant::Ghost)
                                        .size(Size::IconSm)
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            let (name, server) = (n2.clone(), this.server_id.clone());
                                            let weak = cx.entity().downgrade();
                                            dialog_action::confirm(
                                                window,
                                                cx,
                                                "Delete volume",
                                                format!(
                                                    "The volume \"{name}\" will be removed from Docker. This action cannot be undone."
                                                ),
                                                move |window, cx| {
                                                    let (name, server, weak) = (name.clone(), server.clone(), weak.clone());
                                                    let request = api::call(cx, move |c| async move {
                                                        docker_volume::remove_volume(&c, &name, server.as_deref()).await
                                                    });
                                                    dialog_action::run(
                                                        window,
                                                        cx,
                                                        request,
                                                        "Volume deleted",
                                                        "Error deleting volume",
                                                        move |_, cx| {
                                                            weak.update(cx, |this, cx| this.load(cx)).ok();
                                                        },
                                                    );
                                                },
                                            );
                                        }))
                                        .child(trash_2().text_color(color::destructive())),
                                );
                            table::data_row(
                                ("volume", i),
                                &COLUMNS,
                                vec![
                                    cell::truncate(v.name.clone()).font_weight(FontWeight::MEDIUM).into_any_element(),
                                    badge(Badge::Outline, v.driver.clone()).into_any_element(),
                                    cell::muted(v.scope.clone()).into_any_element(),
                                    size_cell,
                                    cell::mono(v.mountpoint.clone(), cx).into_any_element(),
                                    actions.into_any_element(),
                                ],
                                i + 1 == count,
                            )
                            .into_any_element()
                        })
                        .collect()
                };
                let this = cx.entity().downgrade();
                let header = table::sortable_header(&COLUMNS, {
                    let this = this.clone();
                    move |col, _, cx| {
                        this.update(cx, |this, cx| {
                            this.table.toggle_sort(*col);
                            cx.notify();
                        })
                        .ok();
                    }
                });
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(div().flex().child(input::input(&self.search, px(320.))))
                    .child(table::data_table(header, body))
                    .children(table::pagination("volumes", self.table, len, move |page, _, cx| {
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
                .child(card::header_with_action(
                    card::icon_title(Lucide::HardDrive, "Volumes"),
                    card::description("Manage the Docker volumes of the selected server."),
                    None,
                ))
                .child(card::content_bordered().child(content)),
        )
    }
}
