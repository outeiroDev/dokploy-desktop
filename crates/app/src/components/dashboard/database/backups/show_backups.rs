//! ≈ `components/dashboard/database/backups/show-backups.tsx`: lista de backups
//! programados dunha base de datos ou dun compose, con execución manual, ficheiros,
//! edición, borrado, despregues e restauración.

use std::collections::HashSet;
use std::rc::Rc;

use dokploy_api::routers::{backup, destination, user};
use dokploy_api::schema::ServiceKind;
use dokploy_api::schema::backups::{Backup, BackupsOwner};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{handle_backup, restore_backup, show_backup_files};
use crate::components::dashboard::application::deployments::show_deployments;
use crate::components::icons::data_tools_icons::db_engine_icon;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{self, Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::router::{self, Route, Settings};
use crate::utils::api;

pub struct ShowBackups {
    /// `None` = backups do servidor web (`databaseType="web-server"`, `user.getBackups`).
    kind: Option<ServiceKind>,
    id: String,
    /// `databaseType` (o `router` da base de datos; en compose `postgres` por defecto).
    database_type: String,
    /// `backupType`: `database` | `compose`
    backup_type: &'static str,
    data: Option<BackupsOwner>,
    /// `destination.all` (`None` mentres carga).
    destinations: Option<usize>,
    /// `activeManualBackup`
    manual: HashSet<String>,
    removing: bool,
}

impl ShowBackups {
    pub fn new(kind: ServiceKind, id: &str, cx: &mut Context<Self>) -> Self {
        let compose = kind == ServiceKind::Compose;
        Self::build(
            Some(kind),
            id,
            if compose { "postgres".into() } else { kind.router().into() },
            if compose { "compose" } else { "database" },
            cx,
        )
    }

    /// `<ShowBackups id={user.userId} databaseType="web-server" backupType="database" />`
    pub fn web_server(user_id: &str, cx: &mut Context<Self>) -> Self {
        Self::build(None, user_id, "web-server".into(), "database", cx)
    }

    fn build(
        kind: Option<ServiceKind>,
        id: &str,
        database_type: String,
        backup_type: &'static str,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self {
            kind,
            id: id.to_string(),
            database_type,
            backup_type,
            data: None,
            destinations: None,
            manual: HashSet::new(),
            removing: false,
        };
        let request = api::call(cx, |c| async move { destination::all(&c).await });
        cx.spawn(async move |this, cx| {
            let count = request.await.map(|d| d.len()).unwrap_or_default();
            this.update(cx, |this, cx| {
                this.destinations = Some(count);
                cx.notify();
            })
            .ok();
        })
        .detach();
        this.refetch(cx);
        this
    }

    /// `refetch()` de `<db>.one` / `compose.one` / `user.getBackups`.
    fn refetch(&mut self, cx: &mut Context<Self>) {
        let (kind, id) = (self.kind, self.id.clone());
        let request = api::call(cx, move |c| async move {
            match kind {
                Some(kind) => backup::by_service(&c, kind, &id).await,
                None => user::get_backups(&c).await,
            }
        });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(data) => this.data = Some(data),
                    Err(err) => eprintln!("dokploy-desk: {err:#}"),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn on_saved(&self, cx: &mut Context<Self>) -> handle_backup::OnSaved {
        let this = cx.entity().downgrade();
        Rc::new(move |cx| {
            this.update(cx, |this, cx| this.refetch(cx)).ok();
        })
    }

    fn handle_props(&self) -> handle_backup::Props {
        handle_backup::Props {
            id: Some(self.id.clone()),
            backup_id: None,
            database_type: self.database_type.clone(),
            backup_type: self.backup_type.into(),
        }
    }

    fn restore_props(&self) -> restore_backup::Props {
        restore_backup::Props {
            id: self.id.clone(),
            database_type: self.database_type.clone(),
            server_id: self.data.as_ref().and_then(|d| d.server_id.clone()),
            backup_type: self.backup_type.into(),
        }
    }

    /// Botóns "Create Backup" + "Restore Backup". Na cabeceira o servidor web non ten
    /// "Create Backup" (`with_create = false`); no estado baleiro si.
    fn actions(&self, with_create: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut actions = Vec::new();
        if with_create {
            actions.push(
                handle_backup::trigger("create-backup", self.handle_props(), self.on_saved(cx)).into_any_element(),
            );
        }
        actions.push(restore_backup::trigger("restore-backup", self.restore_props()).into_any_element());
        actions
    }

    fn manual_backup(&mut self, b: &Backup, cx: &mut Context<Self>) {
        let backup_id = b.backup_id.clone();
        // `manualBackup<Tipo>`: o do tipo de servizo (en compose, `manualBackupCompose`).
        let kind = if self.backup_type == "compose" { "compose".to_string() } else { self.database_type.clone() };
        self.manual.insert(backup_id.clone());
        cx.notify();
        let id = backup_id.clone();
        let request = api::call(cx, move |c| async move { backup::manual_backup(&c, &kind, &id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.manual.remove(&backup_id);
                match result {
                    Ok(()) => {
                        sonner::success("Manual Backup Successful", None, cx);
                    }
                    Err(_) => {
                        sonner::error("Error creating the manual backup", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn delete(&mut self, backup_id: String, cx: &mut Context<Self>) {
        self.removing = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { backup::remove(&c, &backup_id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.removing = false;
                match result {
                    Ok(()) => {
                        this.refetch(cx);
                        sonner::success("Backup deleted successfully", None, cx);
                    }
                    Err(_) => {
                        sonner::error("Error deleting backup", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn row(&self, ix: usize, b: &Backup, cx: &mut Context<Self>) -> Div {
        let compose = b.backup_type == "compose";
        let enabled = b.enabled.unwrap_or(false);
        let server_id = self.data.as_ref().and_then(|d| d.server_id.clone());
        let info = |label: &'static str, value: String, min_w: f32| {
            div()
                .min_w(px(min_w))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color::muted_foreground())
                        .child(label),
                )
                .child(div().mt_0p5().text_sm().font_weight(FontWeight::MEDIUM).child(value))
        };

        let deployments = b.deployments.clone();
        let this = cx.entity().downgrade();
        let deployments_button = Button::new(("backup-deployments", ix))
            .variant(Variant::Ghost)
            .size(Size::IconSm)
            .size_8()
            .on_click(move |_, window, cx| {
                let this = this.clone();
                show_deployments::open(
                    "backup",
                    deployments.clone(),
                    server_id.clone(),
                    Rc::new(move |_, cx| {
                        this.update(cx, |this, cx| this.refetch(cx)).ok();
                    }),
                    window,
                    cx,
                );
            })
            .child(icon(Lucide::ClipboardList));

        let manual = {
            let b = b.clone();
            let running = self.manual.contains(&b.backup_id);
            div()
                .id(("manual-backup-tip", ix))
                .tooltip(|window, cx| Tooltip::new("Run Manual Backup").build(window, cx))
                .child(
                    Button::new(("manual-backup", ix))
                        .variant(Variant::Ghost)
                        .size(Size::IconSm)
                        .size_8()
                        .loading(running)
                        .on_click(cx.listener(move |this, _, _, cx| this.manual_backup(&b, cx)))
                        .when(!running, |el| el.child(icon(Lucide::Play))),
                )
        };

        let edit = handle_backup::trigger(
            ("edit-backup", ix),
            handle_backup::Props {
                id: None,
                backup_id: Some(b.backup_id.clone()),
                database_type: b.database_type.clone(),
                backup_type: b.backup_type.clone(),
            },
            self.on_saved(cx),
        );

        let delete = {
            let this = cx.entity().downgrade();
            let backup_id = b.backup_id.clone();
            Button::new(("delete-backup", ix))
                .variant(Variant::Ghost)
                .size(Size::IconSm)
                .size_8()
                .loading(self.removing)
                .on_click(move |_, window, cx| {
                    let (this, backup_id) = (this.clone(), backup_id.clone());
                    dialog_action::confirm(
                        window,
                        cx,
                        "Delete Backup",
                        "Are you sure you want to delete this backup?",
                        move |_, cx| {
                            let backup_id = backup_id.clone();
                            this.update(cx, |this, cx| this.delete(backup_id, cx)).ok();
                        },
                    );
                })
                .when(!self.removing, |el| el.child(icon::trash_2().text_color(color::primary())))
        };

        div().child(
            div()
                .flex()
                .w_full()
                .flex_row()
                .items_start()
                .justify_between()
                .gap_4()
                .border_1()
                .border_color(color::border())
                .rounded(radius::lg())
                .p_4()
                .hover(|s| s.bg(color::alpha(color::muted(), 0.5)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .w_full()
                        .gap_4()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .when(compose, |el| {
                                    el.child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .size_10()
                                            .rounded(radius::lg())
                                            .children(db_engine_icon(&b.database_type, px(28.))),
                                    )
                                })
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .when(compose, |el| {
                                            el.child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .child(b.service_name.clone().unwrap_or_default()),
                                                    )
                                                    .child(
                                                        div()
                                                            .px_1p5()
                                                            .py_0p5()
                                                            .rounded_full()
                                                            .bg(color::muted())
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .child(capitalize(&b.database_type)),
                                                    ),
                                            )
                                        })
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(div().size_1p5().rounded_full().bg(if enabled {
                                                    color::green_500()
                                                } else {
                                                    color::red_500()
                                                }))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(color::muted_foreground())
                                                        .child(if enabled { "Active" } else { "Inactive" }),
                                                ),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_x_8()
                                .gap_y_2()
                                .child(info(
                                    "Destination",
                                    b.destination.as_ref().map(|d| d.name.clone()).unwrap_or_default(),
                                    200.,
                                ))
                                .child(info("Database", b.database.clone(), 150.))
                                .child(info("Schedule", b.schedule.clone(), 120.))
                                .child(info("Prefix Storage", b.prefix.clone(), 150.))
                                .when_some(b.custom_name.clone().filter(|n| !n.is_empty()), |el, name| {
                                    el.child(info("Custom Name", name, 150.))
                                })
                                .child(info(
                                    "Keep Latest",
                                    b.keep_latest_count
                                        .filter(|n| *n != 0)
                                        .map_or_else(|| "All".to_string(), |n| n.to_string()),
                                    100.,
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(deployments_button)
                        .child(manual)
                        .child(show_backup_files::trigger(b.backup_id.clone()))
                        .child(edit)
                        .child(delete),
                ),
        )
    }
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

impl Render for ShowBackups {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let backups = self.data.as_ref().map(|d| d.backups.clone()).unwrap_or_default();
        let loaded = self.data.is_some();

        let header = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_4()
            .p_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xl().font_weight(FontWeight::MEDIUM).child("Backups"))
                    .child(card::description(
                        "Add backups to your database to save the data to a different provider.",
                    )),
            )
            .when(!backups.is_empty(), |el| {
                let with_create = self.database_type != "web-server";
                el.child(div().flex().flex_row().gap_4().children(self.actions(with_create, cx)))
            });

        let content = if self.destinations == Some(0) {
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .min_h(px(320.))
                .child(icon(Lucide::DatabaseBackup).size_8().text_color(color::muted_foreground()))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .justify_center()
                        .gap_1()
                        .text_base()
                        .text_color(color::muted_foreground())
                        .child("To create a backup it is required to set at least 1 provider. Please, go to")
                        .child(
                            div()
                                .id("destinations-link")
                                .text_color(color::foreground())
                                .cursor_pointer()
                                .on_click(|_, window, cx| {
                                    router::navigate(Route::Settings(Settings::Destinations), window, cx)
                                })
                                .child("S3 Destinations"),
                        )
                        .child("to do so."),
                )
        } else if loaded && backups.is_empty() {
            div()
                .flex()
                .w_full()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .pt_10()
                .child(icon(Lucide::DatabaseBackup).size_8().text_color(color::muted_foreground()))
                .child(div().text_base().text_color(color::muted_foreground()).child("No backups configured"))
                .child(div().flex().flex_row().gap_4().children(self.actions(true, cx)))
        } else {
            let rows: Vec<Div> = backups.iter().enumerate().map(|(ix, b)| self.row(ix, b, cx)).collect();
            div()
                .flex()
                .flex_col()
                .pt_2()
                .gap_4()
                .when(self.backup_type == "compose", |el| {
                    el.child(alert_block(
                        AlertType::Info,
                        div()
                            .flex()
                            .flex_col()
                            .child(div().font_weight(FontWeight::MEDIUM).child("Compose Backups"))
                            .child("Make sure the compose is running before creating a backup."),
                    ))
                })
                .child(div().flex().flex_col().gap_6().children(rows))
        };

        card::card()
            .bg(color::background())
            .child(header)
            .child(card::card_content().flex().flex_col().gap_4().child(content))
    }
}
