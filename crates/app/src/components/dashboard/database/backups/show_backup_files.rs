//! ≈ `components/dashboard/database/backups/show-backup-files.tsx`: ficheiros gardados no
//! destino por un backup, con descarga (URL firmada que se abre no navegador).

use dokploy_api::routers::backup;
use dokploy_api::schema::backups::BackupFile;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::restore_backup::format_bytes;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{sonner, table};
use crate::globals::color;
use crate::utils::api::{self, Remote};
use crate::utils::date::to_locale_string;

/// O botón `FolderOpen` ("Backup Files") que abre o diálogo.
pub fn trigger(backup_id: String) -> Stateful<Div> {
    div()
        .id(SharedString::from(format!("backup-files-{backup_id}")))
        .tooltip(|window, cx| Tooltip::new("Backup Files").build(window, cx))
        .child(
            Button::new(SharedString::from(format!("backup-files-button-{backup_id}")))
                .variant(Variant::Ghost)
                .size(Size::IconSm)
                .size_8()
                .on_click(move |_, window, cx| open(backup_id.clone(), window, cx))
                .child(icon(Lucide::FolderOpen)),
        )
}

pub struct ShowBackupFiles {
    backup_id: String,
    files: Remote<Vec<BackupFile>>,
    /// `download.variables.fileName` mentres se pide a URL.
    downloading: Option<String>,
}

fn open(backup_id: String, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| ShowBackupFiles::new(backup_id, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(768.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Backup Files"))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child("Files stored in the destination for this backup."),
                    ),
            )
            .child(view.clone())
    });
}

impl ShowBackupFiles {
    fn new(backup_id: String, cx: &mut Context<Self>) -> Self {
        let id = backup_id.clone();
        let request = api::call(cx, move |c| async move { backup::list_backup_files_by_backup_id(&c, &id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.files = result.into();
                cx.notify();
            })
            .ok();
        })
        .detach();
        Self {
            backup_id,
            files: Remote::Loading,
            downloading: None,
        }
    }

    /// `backup.getDownloadUrl` e `window.location.assign(url)`.
    fn download(&mut self, file_name: String, cx: &mut Context<Self>) {
        self.downloading = Some(file_name.clone());
        cx.notify();
        let backup_id = self.backup_id.clone();
        let request = api::call(cx, move |c| async move { backup::get_download_url(&c, &backup_id, &file_name).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.downloading = None;
                match result {
                    Ok(url) if !url.is_empty() => cx.open_url(&url),
                    Ok(_) => {
                        sonner::error("rclone link returned no URL", cx);
                    }
                    Err(err) => {
                        let message = crate::components::dashboard::shared::show_external_credentials::api_message(&err)
                            .unwrap_or_else(|| format!("{err:#}"));
                        sonner::error(message, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ShowBackupFiles {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let files = match &self.files {
            Remote::Loading => {
                return div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .py_16()
                    .child(icon(Lucide::LoaderCircle).size_5().text_color(color::muted_foreground()))
                    .into_any_element();
            }
            Remote::Failed(e) => return alert_block(AlertType::Error, e.clone()).into_any_element(),
            Remote::Ready(files) => files.clone(),
        };
        if files.is_empty() {
            return div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .py_16()
                .child(icon(Lucide::DatabaseBackup).size_8().text_color(color::muted_foreground()))
                .child(div().text_base().text_color(color::muted_foreground()).child("No backup files found yet"))
                .into_any_element();
        }
        let busy = self.downloading.is_some();
        let last = files.len().saturating_sub(1);
        let header = div()
            .flex()
            .w_full()
            .border_b_1()
            .border_color(color::border())
            .child(table::head().flex_1().child("File"))
            .child(table::head().w(px(200.)).child("Date"))
            .child(table::head().w(px(100.)).child("Size"))
            .child(table::head().w_16());
        let rows = files.into_iter().enumerate().map(|(ix, file)| {
            let date = file
                .mod_time
                .as_deref()
                .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
                .map(|d| to_locale_string(d.with_timezone(&chrono::Utc)))
                .unwrap_or_else(|| "—".into());
            let downloading = self.downloading.as_deref() == Some(file.name.as_str());
            let name = file.name.clone();
            table::row(("backup-file", ix), ix == last)
                .child(
                    table::cell()
                        .flex_1()
                        .min_w_0()
                        .font_weight(FontWeight::MEDIUM)
                        .gap_1p5()
                        .when(file.name.ends_with(".bin"), |el| {
                            el.child(
                                div()
                                    .id(("encrypted", ix))
                                    .tooltip(|window, cx| {
                                        Tooltip::new("Encrypted. Restoring it from Dokploy decrypts it.").build(window, cx)
                                    })
                                    .child(icon(Lucide::Lock).size_3p5().text_color(color::muted_foreground())),
                            )
                        })
                        .child(div().min_w_0().whitespace_normal().child(file.name.clone())),
                )
                .child(table::cell().w(px(200.)).text_sm().text_color(color::muted_foreground()).child(date))
                .child(
                    table::cell()
                        .w(px(100.))
                        .text_sm()
                        .text_color(color::muted_foreground())
                        .child(format_bytes(file.size)),
                )
                .child(
                    table::cell().w_16().child(
                        Button::new(("download", ix))
                            .variant(Variant::Ghost)
                            .size(Size::IconSm)
                            .size_8()
                            .disabled(busy && !downloading)
                            .loading(downloading)
                            .on_click(cx.listener(move |this, _, _, cx| this.download(name.clone(), cx)))
                            .when(!downloading, |b| b.child(icon(Lucide::Download))),
                    ),
                )
        });
        div()
            .id("backup-files-scroll")
            .h(window.viewport_size().height * 0.6)
            .overflow_y_scroll()
            .child(div().flex().flex_col().w_full().text_sm().child(header).children(rows))
            .into_any_element()
    }
}
