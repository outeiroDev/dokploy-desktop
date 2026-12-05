//! ≈ `components/dashboard/docker/disk-usage/show-disk-usage.tsx`
//! (`docker system df` + caché de build con "Prune build cache").

use dokploy_api::routers::docker_disk_usage;
use dokploy_api::schema::docker::{BuildCacheEntry, DiskUsageItem};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::docker::cell;
use crate::components::shared::dialog_action;
use crate::components::ui::badge::{Variant as Badge, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon, trash_2};
use crate::components::ui::table::{self, Column, TableState, Width};
use crate::components::ui::card;
use crate::components::ui::input;
use crate::globals::color;
use crate::utils::api;

const SM: f32 = 640.;
const LG: f32 = 1024.;

/// `STAT_CARDS`: (tipo en `docker system df`, título, icona).
const STAT_CARDS: [(&str, &str, Lucide); 4] = [
    ("Images", "Images", Lucide::Layers),
    ("Containers", "Containers", Lucide::Boxes),
    ("Local Volumes", "Volumes", Lucide::HardDrive),
    ("Build Cache", "Build Cache", Lucide::Database),
];

const COLUMNS: [Column; 8] = [
    Column::new("Cache ID", Width::Fixed(160.)),
    Column::new("Type", Width::Fixed(120.)),
    Column::plain("Description", Width::Flex(2.)),
    Column::new("Size", Width::Fixed(100.)),
    Column::plain("Created", Width::Fixed(120.)),
    Column::plain("Last Used", Width::Fixed(120.)),
    Column::new("Usage", Width::Fixed(90.)),
    Column::plain("Flags", Width::Fixed(130.)),
];

pub struct ShowDiskUsage {
    server_id: Option<String>,
    usage: Option<Vec<DiskUsageItem>>,
    cache: Option<Vec<BuildCacheEntry>>,
    pruning: bool,
    search: Entity<InputState>,
    table: TableState,
    _input: Subscription,
}

fn usage_count(e: &BuildCacheEntry) -> String {
    match &e.usage_count {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Null => "0".into(),
        v => v.to_string(),
    }
}

impl ShowDiskUsage {
    pub fn new(server_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = input::state("Search by id, type or description...", window, cx);
        let _input = cx.subscribe_in(&search, window, |this, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.table.page = 0;
                cx.notify();
            }
        });
        let mut this = Self {
            server_id,
            usage: None,
            cache: None,
            pruning: false,
            search,
            // `{ id: "Size", desc: true }`
            table: TableState::new(Some((3, true)), 10),
            _input,
        };
        this.load(cx);
        this
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let (s1, s2) = (self.server_id.clone(), self.server_id.clone());
        let usage = api::call(cx, move |c| async move { docker_disk_usage::get_disk_usage(&c, s1.as_deref()).await });
        let cache = api::call(cx, move |c| async move { docker_disk_usage::get_build_cache(&c, s2.as_deref()).await });
        cx.spawn(async move |this, cx| {
            let usage = usage.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                this.usage = Some(usage);
                cx.notify();
            })
            .ok();
            let cache = cache.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                this.cache = Some(cache);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn prune(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pruning = true;
        cx.notify();
        let server = self.server_id.clone();
        let weak = cx.entity().downgrade();
        let request = api::call(cx, move |c| async move { docker_disk_usage::prune_build_cache(&c, server.as_deref()).await });
        window
            .spawn(cx, async move |cx| {
                let result = request.await;
                cx.update(|window, cx| {
                    weak.update(cx, |this, cx| {
                        this.pruning = false;
                        if result.is_ok() {
                            this.load(cx);
                        }
                        cx.notify();
                    })
                    .ok();
                    match result {
                        Ok(()) => dialog_action::success(window, cx, "Build cache pruned"),
                        Err(err) => dialog_action::error(window, cx, "Error pruning build cache", format!("{err:#}")),
                    }
                })
                .ok();
            })
            .detach();
    }

    fn stat_card(&self, kind: &str, title: &'static str, lucide: Lucide) -> AnyElement {
        let item = self.usage.as_ref().and_then(|u| u.iter().find(|i| i.kind == kind));
        let body = if self.usage.is_none() {
            div()
                .mt_3()
                .flex()
                .items_center()
                .gap_2()
                .text_sm()
                .text_color(color::muted_foreground())
                .child(icon(Lucide::LoaderCircle))
        } else {
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .mt_2()
                        .text_2xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(item.map_or("-".to_string(), |i| i.size.clone())),
                )
                .child(
                    div()
                        .mt_1()
                        .flex()
                        .flex_wrap()
                        .gap_x_3()
                        .text_xs()
                        .text_color(color::muted_foreground())
                        .child(format!("{} total", item.map_or(0, |i| i.total_count)))
                        .child(format!("{} active", item.map_or(0, |i| i.active)))
                        .child(format!("{} reclaimable", item.map_or("-".to_string(), |i| i.reclaimable.clone()))),
                )
        };
        card::card()
            .p_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_sm()
                    .text_color(color::muted_foreground())
                    .child(icon(lucide))
                    .child(title),
            )
            .child(body)
            .into_any_element()
    }
}

impl Render for ShowDiskUsage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = f32::from(window.viewport_size().width);
        let cols = if width >= LG { 4 } else if width >= SM { 2 } else { 1 };
        let cards: Vec<AnyElement> = STAT_CARDS.iter().map(|(k, t, i)| self.stat_card(k, t, *i)).collect();
        let mut stat_rows = Vec::new();
        let mut it = cards.into_iter().peekable();
        while it.peek().is_some() {
            stat_rows.push(
                div()
                    .flex()
                    .gap_4()
                    .children(it.by_ref().take(cols).map(|c| div().flex_1().min_w_0().child(c))),
            );
        }

        let content = match &self.cache {
            None => card::loading(px(400.)).into_any_element(),
            Some(list) if list.is_empty() => card::empty(
                Lucide::Database,
                "No build cache found",
                "Layers cached by \"docker build\" on this server will appear here.",
                px(400.),
            )
            .into_any_element(),
            Some(list) => {
                let q = self.search.read(cx).value().to_lowercase();
                let mut rows: Vec<BuildCacheEntry> = list
                    .iter()
                    .filter(|e| {
                        q.trim().is_empty()
                            || e.id.to_lowercase().contains(&q)
                            || e.description.to_lowercase().contains(&q)
                            || e.kind.to_lowercase().contains(&q)
                    })
                    .cloned()
                    .collect();
                self.table.sort(&mut rows, |col, a, b| match col {
                    0 => a.id.cmp(&b.id),
                    1 => a.kind.cmp(&b.kind),
                    3 => a.size_bytes.total_cmp(&b.size_bytes),
                    _ => usage_count(a).cmp(&usage_count(b)),
                });
                let len = rows.len();
                let range = self.table.range(len);
                let count = range.len();
                let body: Vec<AnyElement> = if rows.is_empty() {
                    vec![table::message_row("No build cache entries match your filters.").into_any_element()]
                } else {
                    rows[range]
                        .iter()
                        .enumerate()
                        .map(|(i, e)| {
                            let flags = div()
                                .flex()
                                .gap_1()
                                .when(e.in_use, |el| el.child(badge(Badge::Blue, "In use")))
                                .when(e.shared, |el| el.child(badge(Badge::Outline, "Shared")));
                            table::data_row(
                                ("cache", i),
                                &COLUMNS,
                                vec![
                                    cell::mono(e.id.chars().take(16).collect::<String>(), cx).into_any_element(),
                                    badge(Badge::Outline, e.kind.clone()).into_any_element(),
                                    cell::small(if e.description.is_empty() { "-".into() } else { e.description.clone() })
                                        .into_any_element(),
                                    cell::muted(e.size.clone()).into_any_element(),
                                    cell::small(e.created_since.clone()).into_any_element(),
                                    cell::small(e.last_used_since.clone()).into_any_element(),
                                    cell::muted(usage_count(e)).into_any_element(),
                                    flags.into_any_element(),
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
                    .children(table::pagination("cache", self.table, len, move |page, _, cx| {
                        this.update(cx, |this, cx| {
                            this.table.page = *page;
                            cx.notify();
                        })
                        .ok();
                    }))
                    .into_any_element()
            }
        };

        let prune = Button::new("prune-cache")
            .variant(Variant::Outline)
            .size(Size::Sm)
            .disabled(self.pruning)
            .on_click(cx.listener(|_, _, window, cx| {
                let weak = cx.entity().downgrade();
                dialog_action::confirm(
                    window,
                    cx,
                    "Prune build cache",
                    "This will remove all build cache entries that are not currently in use. This action cannot be undone.",
                    move |window, cx| {
                        weak.update(cx, |this, cx| this.prune(window, cx)).ok();
                    },
                );
            }))
            .child(trash_2().mr_1())
            .child("Prune build cache");

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .child(div().flex().flex_col().gap_4().children(stat_rows))
            .child(
                card::outer().child(
                    card::inner()
                        .child(card::header_with_action(
                            card::icon_title(Lucide::Gauge, "Build Cache"),
                            card::description("Cache layers kept by the Docker builder on the selected server."),
                            Some(prune.into_any_element()),
                        ))
                        .child(card::content_bordered().child(content)),
                ),
            )
    }
}
