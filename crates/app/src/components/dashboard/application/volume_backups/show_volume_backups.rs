//! ≈ `volume-backups/show-volume-backups.tsx` (`ShowVolumeBackups`): os volume backups
//! dun servizo, con execución manual, despregues, edición, borrado e restauración.

use std::collections::HashSet;
use std::rc::Rc;

use dokploy_api::routers::{deployment, volume_backups};
use dokploy_api::schema::volume_backups::VolumeBackup;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::handle_volume_backups::{self, Target};
use super::restore_volume_backups::{self, restore_button};
use crate::components::dashboard::application::deployments::show_deployments;
use crate::components::shared::dialog_action;
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::card::{card, card_content, card_header, card_title, description};
use crate::components::ui::icon::{Lucide, icon, trash_2};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::{Callback, api};

pub struct ShowVolumeBackups {
    target: Target,
    /// `serverId` do servizo (para restaurar).
    server_id: Option<String>,
    backups: Option<Vec<VolumeBackup>>,
    running: HashSet<String>,
    deleting: bool,
    _load: Option<Task<()>>,
}

impl ShowVolumeBackups {
    pub fn new(target: Target, server_id: Option<String>, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            target,
            server_id,
            backups: None,
            running: HashSet::new(),
            deleting: false,
            _load: None,
        };
        this.refetch(cx);
        this
    }

    pub fn set_server_id(&mut self, server_id: Option<String>, cx: &mut Context<Self>) {
        self.server_id = server_id;
        cx.notify();
    }

    /// `refetchVolumeBackups()` / `utils.volumeBackups.list.invalidate()`
    fn refetch(&mut self, cx: &mut Context<Self>) {
        let (id, kind) = (self.target.id.clone(), self.target.service_type);
        let request = api::call(cx, move |c| async move { volume_backups::list(&c, &id, kind).await });
        self._load = Some(cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.backups = Some(result.unwrap_or_default());
                cx.notify();
            })
            .ok();
        }));
    }

    fn on_saved(&self, cx: &Context<Self>) -> Callback {
        let this = cx.entity().downgrade();
        Rc::new(move |_, cx| {
            this.update(cx, |this, cx| this.refetch(cx)).ok();
        })
    }

    fn restore_target(&self) -> restore_volume_backups::Target {
        restore_volume_backups::Target {
            id: self.target.id.clone(),
            service_type: self.target.service_type,
            server_id: self.server_id.clone(),
        }
    }

    fn run_manually(&mut self, id: String, cx: &mut Context<Self>) {
        self.running.insert(id.clone());
        cx.notify();
        let vb = id.clone();
        let request = api::call(cx, move |c| async move { volume_backups::run_manually(&c, &vb).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        sonner::success("Volume backup run successfully", None, cx);
                        this.refetch(cx);
                    }
                    Err(_) => {
                        sonner::error("Error running volume backup", cx);
                    }
                }
                this.running.remove(&id);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn delete(&mut self, id: String, cx: &mut Context<Self>) {
        self.deleting = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { volume_backups::delete(&c, &id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.deleting = false;
                match result {
                    Ok(()) => {
                        this.refetch(cx);
                        sonner::success("Volume backup deleted successfully", None, cx);
                    }
                    Err(_) => {
                        sonner::error("Error deleting volume backup", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `<ShowDeploymentsModal id type="volumeBackup" serverId>`: carga `deployment.allByType`.
    fn open_deployments(&self, id: String, server_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let request = api::call(cx, move |c| async move { deployment::all_by_type(&c, &id, "volumeBackup").await });
        let on_changed = self.on_saved(cx);
        cx.spawn_in(window, async move |_, cx| {
            let deployments = request.await.unwrap_or_default();
            cx.update(|window, cx| {
                show_deployments::open("volumeBackup", deployments, server_id, on_changed, window, cx)
            })
            .ok();
        })
        .detach();
    }

    fn add_button(&self, id: &'static str, cx: &Context<Self>) -> Button {
        let (target, on_saved) = (self.target.clone(), self.on_saved(cx));
        Button::new(id)
            .on_click(move |_, window, cx| handle_volume_backups::open(target.clone(), None, on_saved.clone(), window, cx))
            .child(icon(Lucide::CirclePlus).mr_2())
            .child("Add Volume Backup")
    }

    fn backup_row(&self, ix: usize, vb: &VolumeBackup, cx: &Context<Self>) -> Div {
        let id = vb.volume_backup_id.clone();
        let running = self.running.contains(&id);
        let this = cx.entity().downgrade();
        let enabled = vb.enabled.unwrap_or(false);

        let deployments_button = {
            let (this, id, server_id) = (this.clone(), id.clone(), vb.server_id());
            Button::new(("vb-deployments", ix))
                .variant(Variant::Ghost)
                .size(Size::Icon)
                .on_click(move |_, window, cx| {
                    this.update(cx, |this, cx| this.open_deployments(id.clone(), server_id.clone(), window, cx))
                        .ok();
                })
                .child(icon(Lucide::ClipboardList))
        };
        let run_button = {
            let (this, id) = (this.clone(), id.clone());
            div()
                .id(("vb-run-tip", ix))
                .tooltip(|window, cx| Tooltip::new("Run Manual Volume Backup").build(window, cx))
                .child(
                    Button::new(("vb-run", ix))
                        .variant(Variant::Ghost)
                        .size(Size::Icon)
                        .disabled(running)
                        .on_click(move |_, _, cx| {
                            this.update(cx, |this, cx| this.run_manually(id.clone(), cx)).ok();
                        })
                        .child(icon(if running { Lucide::LoaderCircle } else { Lucide::Play })),
                )
        };
        let edit_button = {
            let (target, on_saved, id) = (self.target.clone(), self.on_saved(cx), id.clone());
            Button::new(("vb-edit", ix))
                .variant(Variant::Ghost)
                .size(Size::Icon)
                .on_click(move |_, window, cx| {
                    handle_volume_backups::open(target.clone(), Some(id.clone()), on_saved.clone(), window, cx)
                })
                .child(icon(Lucide::SquarePen).size_3p5().text_color(color::primary()))
        };
        let delete_button = Button::new(("vb-delete", ix))
            .variant(Variant::Ghost)
            .size(Size::Icon)
            .loading(self.deleting)
            .on_click(move |_, window, cx| {
                let (this, id) = (this.clone(), id.clone());
                dialog_action::confirm(
                    window,
                    cx,
                    "Delete Volume Backup",
                    "Are you sure you want to delete this volume backup?",
                    move |_, cx| {
                        this.update(cx, |this, cx| this.delete(id.clone(), cx)).ok();
                    },
                );
            })
            .when(!self.deleting, |b| b.child(trash_2().text_color(color::primary())));

        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_y_2()
            .w_full()
            .p_3()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .bg(color::alpha(color::muted(), 0.5))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_3()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .justify_center()
                            .size_9()
                            .rounded_full()
                            .bg(color::alpha(color::primary(), 0.05))
                            .child(icon(Lucide::DatabaseBackup).text_color(color::alpha(color::primary(), 0.7))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(vb.name.clone()))
                                    .child(
                                        badge(
                                            if enabled { BadgeVariant::Default } else { BadgeVariant::Secondary },
                                            if enabled { "Enabled" } else { "Disabled" },
                                        )
                                        .text_size(px(10.))
                                        .px_1()
                                        .py_0(),
                                    ),
                            )
                            .child(
                                div().flex().items_center().gap_2().child(
                                    badge(BadgeVariant::Outline, format!("Cron: {}", vb.cron_expression))
                                        .text_size(px(10.))
                                        .font_family("monospace"),
                                ),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap_1p5()
                    .ml_3()
                    .child(deployments_button)
                    .child(run_button)
                    .child(edit_button)
                    .child(delete_button),
            )
    }
}

impl Render for ShowVolumeBackups {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let has_backups = self.backups.as_ref().is_some_and(|b| !b.is_empty());
        let muted = color::muted_foreground();

        let body = match &self.backups {
            None => div()
                .flex()
                .gap_4()
                .w_full()
                .items_center()
                .justify_center()
                .min_h(viewport.height * 0.45)
                .text_color(color::alpha(muted, 0.7))
                .child(icon(Lucide::LoaderCircle))
                .child(div().text_sm().child("Loading volume backups...")),
            Some(list) if !list.is_empty() => {
                // `grid xl:grid-cols-2 gap-4 grid-cols-1`
                let cols = if f32::from(viewport.width) >= 1280. { 2 } else { 1 };
                let rows: Vec<Div> = list.iter().enumerate().map(|(ix, vb)| self.backup_row(ix, vb, cx)).collect();
                let mut grid = Vec::new();
                let mut rows = rows.into_iter().peekable();
                while rows.peek().is_some() {
                    let row: Vec<Div> = rows.by_ref().take(cols).map(|c| div().flex_1().min_w_0().child(c)).collect();
                    let missing = cols - row.len();
                    grid.push(
                        div()
                            .flex()
                            .gap_4()
                            .children(row)
                            .when(missing > 0, |el| el.child(div().flex_1().min_w_0())),
                    );
                }
                div().flex().flex_col().gap_4().children(grid)
            }
            Some(_) => div()
                .flex()
                .flex_col()
                .gap_2()
                .items_center()
                .justify_center()
                .py_12()
                .rounded(radius::lg())
                .child(icon(Lucide::DatabaseBackup).size_8().mb_4().text_color(muted))
                .child(div().text_lg().font_weight(FontWeight::MEDIUM).text_color(muted).child("No volume backups"))
                .child(
                    div()
                        .text_sm()
                        .mt_1()
                        .text_color(muted)
                        .child("Create your first volume backup to automate your workflows"),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .child(self.add_button("add-volume-backup-empty", cx))
                        .child(restore_button("restore-volume-backup-empty", self.restore_target())),
                ),
        };

        // `<Card className="bg-background h-full min-h-[50vh]">`
        card()
            .bg(color::background())
            .min_h(viewport.height * 0.5)
            .child(
                card_header()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(card_title("Volume Backups").text_xl())
                            .child(description(
                                "Schedule volume backups to run automatically at specified intervals",
                            )),
                    )
                    .child(div().flex().flex_wrap().items_center().gap_2().when(has_backups, |el| {
                        el.child(self.add_button("add-volume-backup", cx))
                            .child(restore_button("restore-volume-backup", self.restore_target()))
                    })),
            )
            .child(card_content().child(body))
    }
}
