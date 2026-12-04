//! ≈ `components/dashboard/file-system/show-traefik-system.tsx` + a árbore de
//! `components/ui/file-tree.tsx` (cartafoles colapsables, ficheiros seleccionables).

use std::collections::HashSet;

use dokploy_api::routers::settings;
use dokploy_api::schema::TreeItem;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::show_traefik_file::ShowTraefikFile;
use crate::components::compat_sst::alert_block::{AlertType, alert_block};
use crate::components::compat_sst::card;
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};
use crate::utils::api;

pub struct ShowTraefikSystem {
    server_id: Option<String>,
    directories: Option<Vec<TreeItem>>,
    error: Option<String>,
    expanded: HashSet<String>,
    selected: Option<String>,
    file: Option<Entity<ShowTraefikFile>>,
}

impl ShowTraefikSystem {
    pub fn new(server_id: Option<String>, cx: &mut Context<Self>) -> Self {
        let server = server_id.clone();
        // `retry: 2`
        let request = api::call(cx, move |c| async move {
            let mut last = None;
            for _ in 0..3 {
                match settings::read_directories(&c, server.as_deref()).await {
                    Ok(dirs) => return Ok(dirs),
                    Err(err) => last = Some(err),
                }
            }
            Err(last.expect("polo menos un intento"))
        });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(dirs) => this.directories = Some(dirs),
                    Err(err) => this.error = Some(format!("{err:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        Self {
            server_id,
            directories: None,
            error: None,
            expanded: HashSet::new(),
            selected: None,
            file: None,
        }
    }

    /// `handleSelectChange`: os cartafoles ábrense/péchanse; os ficheiros abren o editor.
    fn select(&mut self, item: &TreeItem, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = Some(item.id.clone());
        if item.is_dir() {
            if !self.expanded.remove(&item.id) {
                self.expanded.insert(item.id.clone());
            }
        } else {
            let (path, server) = (item.id.clone(), self.server_id.clone());
            self.file = Some(cx.new(|cx| ShowTraefikFile::new(path, server, window, cx)));
        }
        cx.notify();
    }

    fn tree_items(&self, items: &[TreeItem], depth: usize, out: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        for item in items {
            let selected = self.selected.as_deref() == Some(item.id.as_str());
            let open = self.expanded.contains(&item.id);
            let it = item.clone();
            let row = div()
                .id(SharedString::from(format!("tree-{}", item.id)))
                .flex()
                .items_center()
                .w_full()
                .h_7()
                .px_2()
                .ml(px(24. * depth as f32))
                .rounded(radius::lg())
                .cursor_pointer()
                .hover(|s| s.bg(color::alpha(color::muted(), 0.8)))
                .when(selected, |el| el.bg(color::border()))
                .on_click(cx.listener(move |this, _, window, cx| this.select(&it, window, cx)))
                .child(
                    icon(if item.is_dir() { Lucide::Folder } else { Lucide::Workflow })
                        .mr_2()
                        .text_color(color::alpha(color::foreground(), 0.5)),
                )
                .child(div().flex_1().min_w_0().truncate().text_sm().font_family("monospace").child(item.name.clone()))
                .when(item.is_dir(), |el| {
                    el.child(
                        icon(Lucide::ChevronRight)
                            .ml_auto()
                            .text_color(color::alpha(color::foreground(), 0.5))
                            .when(open, |i| i.rotate(percentage(0.25))),
                    )
                });
            out.push(row.into_any_element());
            if item.is_dir() && open {
                if item.children.is_empty() {
                    out.push(
                        div()
                            .pl_6()
                            .ml(px(24. * (depth + 1) as f32))
                            .text_sm()
                            .text_color(color::muted_foreground())
                            .child("No items")
                            .into_any_element(),
                    );
                }
                self.tree_items(&item.children, depth + 1, out, cx);
            }
        }
    }
}

/// Estado baleiro con icona redonda (`size-14 rounded-full bg-muted`).
fn empty(icon_name: Lucide, title: &'static str, body: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_4()
        .w_full()
        .items_center()
        .justify_center()
        .rounded(radius::lg())
        .border_1()
        .border_dashed()
        .border_color(color::border())
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(56.)) // size-14
                .rounded_full()
                .bg(color::muted())
                .child(icon(icon_name).size_7().text_color(color::muted_foreground())),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .px_4()
                .text_center()
                .child(div().text_base().font_weight(FontWeight::MEDIUM).child(title))
                .child(div().text_sm().text_color(color::muted_foreground()).child(body)),
        )
}

impl Render for ShowTraefikSystem {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tall = window.viewport_size().height * 0.55;
        let wide = f32::from(window.viewport_size().width) >= 1024.;

        let body: AnyElement = if let Some(err) = &self.error {
            alert_block(AlertType::Error, err.clone()).w_full().into_any_element()
        } else if let Some(dirs) = &self.directories {
            if dirs.is_empty() {
                empty(
                    Lucide::FolderOpen,
                    "No configuration files found",
                    "There are no directories or files in /etc/dokploy/traefik on this server yet.",
                )
                .h(tall)
                .into_any_element()
            } else {
                let mut rows = Vec::new();
                self.tree_items(dirs, 0, &mut rows, cx);
                let tree = div()
                    .id("traefik-tree")
                    .flex_shrink_0()
                    .when(wide, |el| el.w(px(304.)).h(px(660.)))
                    .when(!wide, |el| el.w_full().max_h(px(400.)))
                    .overflow_y_scroll()
                    .rounded(radius::lg())
                    .border_1()
                    .border_color(color::border())
                    .p_2()
                    .children(rows);
                let file: AnyElement = match &self.file {
                    Some(file) => file.clone().into_any_element(),
                    None => empty(
                        Lucide::MousePointerClick,
                        "Select a file to edit",
                        "Choose a file from the tree on the left to view and edit its contents.",
                    )
                    .h_full()
                    .min_h(px(300.))
                    .into_any_element(),
                };
                div()
                    .flex()
                    .when(wide, |el| el.flex_row().gap_10())
                    .when(!wide, |el| el.flex_col().gap_4())
                    .w_full()
                    .child(tree)
                    .child(div().flex_1().min_w_0().child(file))
                    .into_any_element()
            }
        } else {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .w_full()
                .h(tall)
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color::muted_foreground())
                        .child("Loading..."),
                )
                .child(icon(Lucide::LoaderCircle).size_8().text_color(color::muted_foreground()))
                .into_any_element()
        };

        div().w_full().child(card::page(
            div()
                .flex()
                .flex_col()
                .child(
                    card::header()
                        .child(card::title(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(icon(Lucide::File).size_6().text_color(color::muted_foreground()))
                                .child("Traefik File System"),
                        ))
                        .child(card::description(
                            "Manage all the files and directories in '/etc/dokploy/traefik'.",
                        ))
                        .child(alert_block(
                            AlertType::Warning,
                            "Adding invalid configuration to existing files, can break your Traefik instance, preventing access to your applications.",
                        )),
                )
                .child(div().py_8().px_6().border_t_1().border_color(color::border()).child(body)),
        ))
    }
}
