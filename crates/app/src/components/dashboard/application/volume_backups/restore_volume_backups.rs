//! ≈ `volume-backups/restore-volume-backups.tsx`: escoller destino, ficheiro de backup e
//! volume, e restaurar seguindo os logs da subscrición `restoreVolumeBackupWithLogs`
//! (`DrawerLogs`). As subscricións de tRPC van polo WebSocket `/drawer-logs`.

use std::collections::HashMap;
use std::time::Duration;

use dokploy_api::routers::{backup, destination, volume_backups};
use dokploy_api::schema::volume_backup::BackupFile;
use futures::StreamExt as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::compat_sst::select::SelectOption as Opt;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::api;

/// `formatBytes` de `database/backups/restore-backup.tsx`.
pub fn format_bytes(bytes: f64) -> String {
    if bytes == 0. {
        return "0 Bytes".into();
    }
    const SIZES: [&str; 5] = ["Bytes", "KB", "MB", "GB", "TB"];
    let i = (bytes.ln() / 1024f64.ln()).floor().clamp(0., 4.) as usize;
    let value = bytes / 1024f64.powi(i as i32);
    // `Number.parseFloat(x.toFixed(2))`: sen ceros sobrantes.
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    format!("{text} {}", SIZES[i])
}

/// Props de `RestoreVolumeBackups`.
#[derive(Clone)]
pub struct Target {
    pub id: String,
    /// `"application" | "compose"`
    pub service_type: &'static str,
    pub server_id: Option<String>,
}

/// O disparador por defecto: `<Button variant="outline"><RotateCcw /> Restore Volume Backup</Button>`.
pub fn restore_button(id: &'static str, target: Target) -> Button {
    Button::new(id)
        .variant(Variant::Outline)
        .on_click(move |_, window, cx| open(target.clone(), window, cx))
        .child(icon(Lucide::RotateCcw).mr_2())
        .child("Restore Volume Backup")
}

pub fn open(target: Target, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| RestoreVolumeBackups::new(target, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(512.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(icon(Lucide::RotateCcw).mr_2())
                            .child("Restore Volume Backup"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child("Select a destination and search for volume backup files"),
                    )
                    .child(div().font_weight(FontWeight::NORMAL).child(alert_block(
                        AlertType::Info,
                        "Make sure the volume name is not being used by another container.",
                    ))),
            )
            .child(view.clone())
    });
}

pub struct RestoreVolumeBackups {
    target: Target,
    destination: Entity<SelectState<Vec<Opt>>>,
    destination_id: Option<String>,
    files: Entity<FilePicker>,
    backup_file: String,
    volume_name: Entity<InputState>,
    errors: HashMap<&'static str, &'static str>,
    deploying: bool,
    _subscriptions: Vec<Subscription>,
}

impl RestoreVolumeBackups {
    fn new(target: Target, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let destination = cx.new(|cx| SelectState::new(Vec::<Opt>::new(), None, window, cx).searchable(true));
        let files = cx.new(|cx| FilePicker::new(target.server_id.clone(), window, cx));
        let volume_name = cx.new(|cx| InputState::new(window, cx).placeholder("Enter volume name"));
        let subscriptions = vec![
            cx.subscribe(&destination, |this, _, event: &SelectEvent<Vec<Opt>>, cx| {
                let SelectEvent::Confirm(value) = event;
                this.destination_id = value.clone();
                let id = value.clone();
                this.files.update(cx, |f, cx| f.set_destination(id, cx));
                cx.notify();
            }),
            cx.subscribe(&files, |this, _, event: &FileSelected, cx| {
                this.backup_file = event.0.clone();
                cx.notify();
            }),
        ];

        // `api.destination.all`
        let request = api::call(cx, |c| async move { destination::all_volume(&c).await });
        cx.spawn_in(window, async move |this, cx| {
            let list = request.await.unwrap_or_default();
            this.update_in(cx, |this, window, cx| {
                let options = list.iter().map(|d| Opt::new(d.name.clone(), d.destination_id.clone())).collect();
                this.destination.update(cx, |s, cx| s.set_items(options, window, cx));
            })
            .ok();
        })
        .detach();

        Self {
            target,
            destination,
            destination_id: None,
            files,
            backup_file: String::new(),
            volume_name,
            errors: HashMap::new(),
            deploying: false,
            _subscriptions: subscriptions,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let volume_name = self.volume_name.read(cx).value().to_string();
        self.errors.clear();
        if self.destination_id.as_deref().is_none_or(str::is_empty) {
            self.errors.insert("destinationId", "Destination is required");
        }
        if self.backup_file.is_empty() {
            self.errors.insert("backupFile", "Backup file is required");
        }
        if volume_name.is_empty() {
            self.errors.insert("volumeName", "Volume name is required");
        }
        if !self.errors.is_empty() || self.deploying {
            cx.notify();
            return;
        }
        self.deploying = true;
        cx.notify();

        // A subscrición manda as liñas por unha canle; o diálogo de logs píntaas.
        let (tx, rx) = futures::channel::mpsc::unbounded::<String>();
        let target = self.target.clone();
        let (destination_id, backup_file) = (self.destination_id.clone().unwrap_or_default(), self.backup_file.clone());
        let request = api::call(cx, move |c| async move {
            volume_backups::restore_volume_backup_with_logs(
                &c,
                &target.id,
                target.service_type,
                target.server_id.as_deref(),
                &destination_id,
                &volume_name,
                &backup_file,
                tx,
            )
            .await
        });
        let this = cx.entity().downgrade();
        let logs = cx.new(|cx| DrawerLogs::new(rx, cx));
        open_logs(logs, window, cx);
        cx.spawn_in(window, async move |_, cx| {
            let result = request.await;
            this.update_in(cx, |this, _, cx| {
                this.deploying = false;
                if let Err(err) = result {
                    sonner::error(format!("{err:#}"), cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn message(&self, key: &str) -> Option<Div> {
        self.errors
            .get(key)
            .map(|e| div().text_sm().text_color(color::destructive()).child(*e))
    }
}

impl Render for RestoreVolumeBackups {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = |text: &'static str| div().text_sm().font_weight(FontWeight::MEDIUM).child(text);
        let has_file = !self.backup_file.is_empty();
        let file = self.backup_file.clone();
        let files = self.files.clone();

        let file_badge = has_file.then(|| {
            let copy = file.clone();
            div()
                .flex()
                .items_center()
                .w(px(208.))
                .ml_2()
                .px_2p5()
                .py_0p5()
                .rounded_full()
                .border_1()
                .border_color(color::border())
                .text_xs()
                .child(div().flex_1().min_w_0().truncate().child(file.clone()))
                .child(
                    div()
                        .id("copy-backup-file")
                        .ml_2()
                        .cursor_pointer()
                        .child(icon(Lucide::Copy))
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                            sonner::success("Backup file copied to clipboard", None, cx);
                        }),
                )
        });

        let trigger = Button::new("backup-file-trigger")
            .variant(Variant::Outline)
            .full_width()
            .justify_between()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(!has_file, |el| el.text_color(color::muted_foreground()))
                    .child(if has_file { file.clone() } else { "Search and select a backup file".into() }),
            )
            .child(icon(Lucide::ChevronsUpDown).ml_2().opacity(0.5));

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(label("Destination"))
                    .child(
                        Select::new(&self.destination)
                            .placeholder("Select Destination")
                            .search_placeholder("Search destinations...")
                            .empty(|_, _| div().py_6().text_center().text_sm().child("No destinations found."))
                            .menu_max_h(px(256.)),
                    )
                    .children(self.message("destinationId")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().flex().items_center().child(label("Search Backup Files")).children(file_badge))
                    .child(
                        Popover::new("backup-files-popover")
                            .anchor(Anchor::TopLeft)
                            .trigger(trigger)
                            .p_0()
                            .content(move |_, _, _| files.clone()),
                    )
                    .children(self.message("backupFile")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(label("Volume Name"))
                    .child(Input::new(&self.volume_name).h_10())
                    .children(self.message("volumeName")),
            )
            .child(
                div().flex().justify_end().pt_2().child(
                    Button::new("restore-volume-backup")
                        .loading(self.deploying)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child("Restore"),
                ),
            )
    }
}

/// O ficheiro escollido no buscador.
pub struct FileSelected(pub String);

/// O `Command` do buscador de ficheiros: busca con debounce de 350 ms en `backup.listBackupFiles`.
pub struct FilePicker {
    server_id: Option<String>,
    destination_id: Option<String>,
    search: Entity<InputState>,
    files: Vec<BackupFile>,
    selected: String,
    loading: bool,
    _subscription: Subscription,
    _debounce: Option<Task<()>>,
}

impl EventEmitter<FileSelected> for FilePicker {}

impl FilePicker {
    fn new(server_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search backup files..."));
        let subscription = cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                this.debounced_load(cx);
            }
        });
        Self {
            server_id,
            destination_id: None,
            search,
            files: Vec::new(),
            selected: String::new(),
            loading: false,
            _subscription: subscription,
            _debounce: None,
        }
    }

    fn set_destination(&mut self, destination_id: Option<String>, cx: &mut Context<Self>) {
        self.destination_id = destination_id;
        self.load(cx);
    }

    fn debounced_load(&mut self, cx: &mut Context<Self>) {
        self._debounce = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(350)).await;
            this.update(cx, |this, cx| this.load(cx)).ok();
        }));
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let Some(destination_id) = self.destination_id.clone() else { return };
        let search = self.search.read(cx).value().to_string();
        let server_id = self.server_id.clone();
        self.loading = true;
        cx.notify();
        let request = api::call(cx, move |c| async move {
            backup::list_volume_backup_files(&c, &destination_id, &search, server_id.as_deref()).await
        });
        self._debounce = Some(cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.loading = false;
                this.files = result.unwrap_or_default();
                cx.notify();
            })
            .ok();
        }));
    }

    fn select(&mut self, file: &BackupFile, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = file.path.clone();
        cx.emit(FileSelected(file.path.clone()));
        // Un directorio entra nel; un ficheiro queda como busca.
        let next = if file.is_dir { format!("{}/", file.path) } else { file.path.clone() };
        self.search.update(cx, |i, cx| i.set_value(next, window, cx));
        self._debounce = None;
        self.load(cx);
    }
}

impl Render for FilePicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let search = self.search.read(cx).value().to_string();
        let muted = color::muted_foreground();
        let empty = |text: String| div().py_6().text_center().text_sm().text_color(muted).child(text);
        let body: AnyElement = if self.loading && self.files.is_empty() || self.destination_id.is_none() {
            div().py_6().text_center().text_sm().child("Loading backup files...").into_any_element()
        } else if self.files.is_empty() && !search.is_empty() {
            empty(format!("No backup files found for \"{search}\"")).into_any_element()
        } else if self.files.is_empty() {
            empty("No backup files available".into()).into_any_element()
        } else {
            div()
                .id("backup-files-list")
                .flex()
                .flex_col()
                .w(px(384.))
                .max_h(px(256.))
                .overflow_y_scroll()
                .p_1()
                .children(self.files.iter().enumerate().map(|(ix, file)| {
                    let f = file.clone();
                    div()
                        .id(("backup-file", ix))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .w_full()
                        .px_2()
                        .py_1p5()
                        .rounded(radius::sm())
                        .text_sm()
                        .cursor_pointer()
                        .hover(|s| s.bg(color::secondary()))
                        .on_click(cx.listener(move |this, _, window, cx| this.select(&f, window, cx)))
                        .child(
                            div()
                                .flex()
                                .w_full()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .font_weight(FontWeight::MEDIUM)
                                        .when(file.path.ends_with(".bin"), |el| {
                                            el.child(icon(Lucide::Lock).size_3p5().mr_1p5().text_color(muted))
                                        })
                                        .child(file.path.clone()),
                                )
                                .child(
                                    icon(Lucide::Check)
                                        .ml_auto()
                                        .opacity(if file.path == self.selected { 1. } else { 0. }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_4()
                                .text_xs()
                                .text_color(muted)
                                .child(format!("Size: {}", format_bytes(file.size)))
                                .when(file.is_dir, |el| el.child(div().text_color(color::blue_500()).child("Directory")))
                                .when_some(file.hashes.as_ref().and_then(|h| h.md5.clone()), |el, md5| {
                                    el.child(format!("MD5: {md5}"))
                                }),
                        )
                }))
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .min_w(px(384.))
            .child(
                div()
                    .border_b_1()
                    .border_color(color::border())
                    .child(Input::new(&self.search).h_9().appearance(false)),
            )
            .child(body)
    }
}

/// `DrawerLogs`: "Deployment Logs" coas liñas que chegan da subscrición.
pub struct DrawerLogs {
    lines: Vec<String>,
    scroll: ScrollHandle,
    _stream: Task<()>,
}

impl DrawerLogs {
    fn new(mut rx: futures::channel::mpsc::UnboundedReceiver<String>, cx: &mut Context<Self>) -> Self {
        let stream = cx.spawn(async move |this, cx| {
            while let Some(chunk) = rx.next().await {
                let alive = this.update(cx, |this, cx| {
                    // `parseLogs`: unha liña por salto, sen as baleiras.
                    this.lines.extend(
                        chunk
                            .split('\n')
                            .map(str::trim)
                            .filter(|l| !l.is_empty())
                            .map(str::to_string),
                    );
                    this.scroll.scroll_to_bottom();
                    cx.notify();
                });
                if alive.is_err() {
                    break;
                }
            }
        });
        Self {
            lines: Vec::new(),
            scroll: ScrollHandle::new(),
            _stream: stream,
        }
    }
}

fn open_logs(logs: Entity<DrawerLogs>, window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(740.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Deployment Logs"))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child("Details of the request log entry."),
                    ),
            )
            .child(logs.clone())
    });
}

impl Render for DrawerLogs {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let height = (window.viewport_size().height * 0.7).min(px(720.));
        div()
            .id("drawer-logs")
            .h(height)
            .w_full()
            .rounded(radius::md())
            .bg(rgb(0x050506))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .p_2()
            .font_family("monospace")
            .text_xs()
            .when(self.lines.is_empty(), |el| {
                el.flex()
                    .items_center()
                    .justify_center()
                    .text_color(color::muted_foreground())
                    .child(icon(Lucide::LoaderCircle).size_6())
            })
            .children(self.lines.iter().map(|l| div().py_0p5().child(l.clone())))
    }
}

#[cfg(test)]
mod tests {
    use super::format_bytes;

    #[test]
    fn bytes_like_dokploy() {
        assert_eq!(format_bytes(0.), "0 Bytes");
        assert_eq!(format_bytes(1024.), "1 KB");
        assert_eq!(format_bytes(1536.), "1.5 KB");
        assert_eq!(format_bytes(5. * 1024. * 1024.), "5 MB");
    }
}
