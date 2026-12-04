//! ≈ `components/dashboard/database/backups/restore-backup.tsx`: escoller destino e
//! ficheiro de backup e restauralo, cos logs de `backup.restoreBackupWithLogs` no panel.

use std::time::Duration;

use dokploy_api::routers::{backup, compose, destination, sensitive_action};
use dokploy_api::schema::backups::RestoreInput;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::json;

use super::handle_backup::COMPOSE_DATABASE_TYPES;
use crate::components::dashboard::shared::combobox::{ComboItem, Combobox, ComboboxEvent};
use crate::components::dashboard::shared::drawer_logs::{self, DrawerLogs};
use crate::components::dashboard::shared::form;
use crate::components::dashboard::shared::select_field::{self, State as SelectState};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::color;
use crate::utils::api;

const WIDTH: f32 = 624.;

/// `formatBytes(bytes)`: `1.5 KB`, `12 MB`...
pub fn format_bytes(bytes: i64) -> String {
    if bytes <= 0 {
        return "0 Bytes".into();
    }
    const SIZES: [&str; 5] = ["Bytes", "KB", "MB", "GB", "TB"];
    let i = ((bytes as f64).ln() / 1024f64.ln()).floor() as usize;
    let i = i.min(SIZES.len() - 1);
    let value = bytes as f64 / 1024f64.powi(i as i32);
    // `Number.parseFloat(x.toFixed(2))` quita os ceros sobrantes.
    let mut text = format!("{value:.2}");
    if text.contains('.') {
        text = text.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    format!("{text} {}", SIZES[i])
}

/// As props de `<RestoreBackup>`.
#[derive(Clone)]
pub struct Props {
    pub id: String,
    pub database_type: String,
    pub server_id: Option<String>,
    /// `database` | `compose`
    pub backup_type: String,
}

/// `<Button variant="outline"><RotateCcw /> Restore Backup</Button>`
pub fn trigger(id: impl Into<ElementId>, props: Props) -> Button {
    Button::new(id)
        .variant(Variant::Outline)
        .on_click(move |_, window, cx| open(props.clone(), window, cx))
        .child(icon(Lucide::RotateCcw).mr_2())
        .child("Restore Backup")
}

pub fn open(props: Props, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| RestoreBackup::new(props, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w(px(672.))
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
                            .child("Restore Backup"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child("Select a destination and search for backup files"),
                    ),
            )
            .child(
                div()
                    .id("restore-backup-scroll")
                    .max_h(window.viewport_size().height * 0.75)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}

pub struct RestoreBackup {
    props: Props,
    destination: Entity<Combobox>,
    file: Entity<Combobox>,
    database_name: Entity<InputState>,
    database_type: Entity<SelectState>,
    service_name: Entity<SelectState>,
    loading_services: bool,
    user: Entity<InputState>,
    password: Entity<InputState>,
    root_password: Entity<InputState>,
    /// Rutas que son directorios (`file.IsDir`).
    dirs: std::collections::HashSet<String>,
    errors: Vec<(&'static str, &'static str)>,
    drawer: Entity<DrawerLogs>,
    /// `isDeploying`: a subscription aberta.
    deploying: Option<Task<()>>,
    _search: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl RestoreBackup {
    fn new(props: Props, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let compose = props.backup_type == "compose";
        let destination = cx.new(|cx| {
            Combobox::new("Select Destination", "Search destinations...", "No destinations found.", WIDTH, true, window, cx)
        });
        let file = cx.new(|cx| {
            Combobox::new(
                "Search and select a backup file",
                "Search backup files...",
                "No backup files available",
                WIDTH,
                false,
                window,
                cx,
            )
        });
        let default_name = match props.database_type.as_str() {
            "web-server" => "dokploy",
            "libsql" => "iku.db",
            _ => "",
        };
        let database_name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Enter database name")
                .default_value(default_name)
        });
        let database_type = select_field::state(
            if compose { "postgres" } else { props.database_type.as_str() },
            [COMPOSE_DATABASE_TYPES[0], COMPOSE_DATABASE_TYPES[1], COMPOSE_DATABASE_TYPES[3], COMPOSE_DATABASE_TYPES[2]],
            window,
            cx,
        );
        let service_name = select_field::state("", [("none", "Empty")], window, cx);
        let input = |placeholder: &'static str, masked: bool, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).masked(masked).placeholder(placeholder))
        };
        let user = input("Enter database user", false, window, cx);
        let password = input("Enter database password", true, window, cx);
        let root_password = input("Enter root password", true, window, cx);

        let subs = vec![
            cx.subscribe(&destination, |this, _, e: &ComboboxEvent, cx| {
                if matches!(e, ComboboxEvent::Select(_)) {
                    this.search_files(cx);
                }
            }),
            cx.subscribe_in(&file, window, |this, _, e: &ComboboxEvent, window, cx| match e {
                // `useDebounce(search, 350)`
                ComboboxEvent::Search => {
                    this._search = Some(cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(Duration::from_millis(350)).await;
                        this.update(cx, |this, cx| this.search_files(cx)).ok();
                    }));
                }
                // Escoller un directorio entra nel; un ficheiro deixa a busca no seu nome.
                ComboboxEvent::Select(path) => {
                    let dir = this.dirs.contains(&path.to_string());
                    let next = if dir { format!("{path}/") } else { path.to_string() };
                    this.file.update(cx, |f, cx| f.set_search(next, window, cx));
                    this.search_files(cx);
                    cx.notify();
                }
            }),
            cx.subscribe_in(&database_type, window, |this, _, _: &select_field::Event, window, cx| {
                // `form.setValue("metadata", { serviceName })`
                for state in [&this.user, &this.password, &this.root_password] {
                    state.update(cx, |s, cx| s.set_value("", window, cx));
                }
                cx.notify();
            }),
        ];

        let mut this = Self {
            props,
            destination,
            file,
            database_name,
            database_type,
            service_name,
            loading_services: false,
            user,
            password,
            root_password,
            dirs: Default::default(),
            errors: Vec::new(),
            drawer: DrawerLogs::new(cx),
            deploying: None,
            _search: None,
            _subs: subs,
        };
        this.load(cx);
        if compose {
            this.load_services("cache", window, cx);
        }
        this
    }
}

impl RestoreBackup {
    fn load(&mut self, cx: &mut Context<Self>) {
        let request = api::call(cx, |c| async move { destination::all(&c).await });
        cx.spawn(async move |this, cx| {
            let list = request.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                let items = list
                    .into_iter()
                    .map(|d| ComboItem {
                        value: d.destination_id.into(),
                        label: d.name.into(),
                        ..Default::default()
                    })
                    .collect();
                this.destination.update(cx, |c, cx| c.set_items(items, cx));
            })
            .ok();
        })
        .detach();
    }

    /// `backup.listBackupFiles({ destinationId, search, serverId })`
    fn search_files(&mut self, cx: &mut Context<Self>) {
        let destination_id = self.destination.read(cx).value().to_string();
        if destination_id.is_empty() {
            return;
        }
        let search = self.file.read(cx).search_query(cx);
        let server_id = self.props.server_id.clone();
        self.file.update(cx, |f, cx| f.set_loading(Some("Loading backup files..."), cx));
        let query = search.clone();
        let request = api::call(cx, move |c| async move {
            backup::list_backup_files(&c, &destination_id, &query, server_id.as_deref()).await
        });
        self._search = Some(cx.spawn(async move |this, cx| {
            let files = request.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                this.dirs = files.iter().filter(|f| f.is_dir).map(|f| f.path.clone()).collect();
                let items = files
                    .iter()
                    .map(|f| {
                        let mut detail = format!("Size: {}", format_bytes(f.size));
                        if f.is_dir {
                            detail.push_str("    Directory");
                        }
                        if let Some(md5) = f.hashes.as_ref().and_then(|h| h.md5.as_ref()) {
                            detail.push_str(&format!("    MD5: {md5}"));
                        }
                        ComboItem {
                            value: f.path.clone().into(),
                            label: f.path.clone().into(),
                            detail: Some(detail.into()),
                            locked: f.path.ends_with(".bin"),
                        }
                    })
                    .collect();
                let empty = if search.is_empty() {
                    "No backup files available".to_string()
                } else {
                    format!("No backup files found for \"{search}\"")
                };
                this.file.update(cx, |f, cx| {
                    f.set_items(items, cx);
                    f.set_empty_text(empty, cx);
                    f.set_loading(None, cx);
                });
                cx.notify();
            })
            .ok();
        }));
    }

    /// `compose.loadServices({ composeId: id, type })`
    fn load_services(&mut self, cache_type: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let compose_id = self.props.id.clone();
        self.loading_services = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { compose::load_services(&c, &compose_id, cache_type).await });
        cx.spawn_in(window, async move |this, cx| {
            let services = request.await.unwrap_or_default();
            this.update_in(cx, |this, window, cx| {
                this.loading_services = false;
                let options: Vec<(String, String)> = if services.is_empty() {
                    vec![("none".into(), "Empty".into())]
                } else {
                    services.iter().map(|s| (s.clone(), s.clone())).collect()
                };
                select_field::set_options(&this.service_name, options, window, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn error(&self, key: &str) -> Option<SharedString> {
        self.errors.iter().find(|(k, _)| *k == key).map(|(_, e)| SharedString::from(*e))
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let compose = self.props.backup_type == "compose";
        let destination_id = self.destination.read(cx).value().to_string();
        let backup_file = self.file.read(cx).value().to_string();
        let database_name = form::value(&self.database_name, cx);
        let database_type = select_field::value(&self.database_type, cx);
        let service_name = select_field::value(&self.service_name, cx);
        let service_name = (!service_name.is_empty() && service_name != "none").then_some(service_name);
        let (user, password, root) = (
            form::value(&self.user, cx),
            form::value(&self.password, cx),
            form::value(&self.root_password, cx),
        );

        let mut errors = Vec::new();
        if destination_id.is_empty() {
            errors.push(("destinationId", "Destination is required"));
        }
        if backup_file.is_empty() {
            errors.push(("backupFile", "Backup file is required"));
        }
        if database_name.is_empty() {
            errors.push(("databaseName", "Database name is required"));
        }
        if compose {
            if service_name.is_none() {
                errors.push(("serviceName", "Service name is required for compose backups"));
            }
            match database_type.as_str() {
                "postgres" if user.is_empty() => errors.push(("user", "Database user is required for PostgreSQL")),
                "mariadb" => {
                    if user.is_empty() {
                        errors.push(("user", "Database user is required for MariaDB"));
                    }
                    if password.is_empty() {
                        errors.push(("password", "Database password is required for MariaDB"));
                    }
                }
                "mongo" => {
                    if user.is_empty() {
                        errors.push(("user", "Database user is required for MongoDB"));
                    }
                    if password.is_empty() {
                        errors.push(("password", "Database password is required for MongoDB"));
                    }
                }
                "mysql" if root.is_empty() => errors.push(("rootPassword", "Root password is required for MySQL")),
                _ => {}
            }
        }
        self.errors = errors;
        cx.notify();
        if !self.errors.is_empty() {
            return;
        }

        let metadata = if compose {
            let mut meta = match database_type.as_str() {
                "postgres" => json!({ "postgres": { "databaseUser": user } }),
                "mariadb" => json!({ "mariadb": { "databaseUser": user, "databasePassword": password } }),
                "mongo" => json!({ "mongo": { "databaseUser": user, "databasePassword": password } }),
                "mysql" => json!({ "mysql": { "databaseRootPassword": root } }),
                _ => json!({}),
            };
            meta["serviceName"] = json!(service_name);
            meta
        } else {
            json!({})
        };
        let input = RestoreInput {
            database_id: self.props.id.clone(),
            database_type,
            backup_type: self.props.backup_type.clone(),
            database_name,
            backup_file,
            destination_id,
            metadata,
        };

        // `ensureVerified` (coa API key sempre pasa) e despois a subscription.
        let verify = api::call(cx, |c| async move { sensitive_action::ensure_verified(&c).await });
        cx.spawn_in(window, async move |this, cx| {
            if let Err(err) = verify.await {
                cx.update(|_, cx| sonner::error(format!("{err:#}"), cx)).ok();
                return;
            }
            this.update_in(cx, |this, window, cx| this.restore(input, window, cx)).ok();
        })
        .detach();
    }

    fn restore(&mut self, input: RestoreInput, window: &mut Window, cx: &mut Context<Self>) {
        self.drawer.update(cx, |d, cx| d.clear(cx));
        let drawer = self.drawer.clone();
        self.deploying = Some(drawer_logs::subscribe(
            cx,
            move |c, tx| async move { backup::restore_backup_with_logs(&c, &input, tx).await },
            move |this: &mut Self, line, cx| {
                drawer.update(cx, |d, cx| d.push(&line, cx));
                if line == "Restore completed successfully!" {
                    this.deploying = None;
                }
                cx.notify();
            },
            |this, result, cx| {
                if let Err(err) = result {
                    eprintln!("Restore logs error: {err:#}");
                    sonner::error(format!("{err:#}"), cx);
                }
                this.deploying = None;
                cx.notify();
            },
        ));
        // O panel pintaríase debaixo do diálogo (a capa de diálogos vai por riba), así que
        // pechamos o diálogo e o panel mantén viva a vista (e a subscription) mentres estea aberto.
        let this = cx.entity();
        window.close_dialog(cx);
        drawer_logs::open(
            self.drawer.clone(),
            move |_, cx| {
                this.update(cx, |this, cx| {
                    this.drawer.update(cx, |d, cx| d.clear(cx));
                    this.deploying = None;
                    cx.notify();
                });
            },
            window,
            cx,
        );
        cx.notify();
    }
}

/// Botón secundario cun tooltip (`Fetch` / `Cache`).
fn tooltip_button(id: &'static str, text: &'static str, button: Button) -> Stateful<Div> {
    div()
        .id(id)
        .tooltip(move |window, cx| Tooltip::new(text).build(window, cx))
        .child(button)
}

impl Render for RestoreBackup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let compose = self.props.backup_type == "compose";
        let locked_name = matches!(self.props.database_type.as_str(), "web-server" | "libsql");
        let selected_file = self.file.read(cx).value().to_string();
        let database_type = select_field::value(&self.database_type, cx);

        let file_label = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .child(div().flex_shrink_0().child("Search Backup Files"))
            .when(!selected_file.is_empty(), |el| {
                let copy = selected_file.clone();
                el.child(
                    div()
                        .id("copy-backup-file")
                        .min_w_0()
                        .max_w(px(WIDTH * 0.7))
                        .cursor_pointer()
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                            sonner::success("Backup file copied to clipboard", None, cx);
                        })
                        // `<Badge variant="outline">`
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .min_w_0()
                                .px_2p5()
                                .py_0p5()
                                .rounded_full()
                                .border_1()
                                .border_color(color::border())
                                .text_xs()
                                .child(div().min_w_0().truncate().child(selected_file.clone()))
                                .child(icon(Lucide::Copy).ml_2().flex_shrink_0()),
                        ),
                )
            });

        let metadata = compose.then(|| {
            let user = form::item(form::label("Database User"), form::input(&self.user), None, self.error("user"));
            let password =
                form::item(form::label("Database Password"), form::input(&self.password), None, self.error("password"));
            match database_type.as_str() {
                "postgres" => div().child(user),
                "mariadb" | "mongo" => div().flex().flex_col().gap_4().child(user).child(password),
                "mysql" => div().child(form::item(
                    form::label("Root Password"),
                    form::input(&self.root_password),
                    None,
                    self.error("rootPassword"),
                )),
                _ => div(),
            }
        });

        div()
            .flex()
            .flex_col()
            .gap_4()
            .pr_1()
            .child(form::item(
                form::label("Destination"),
                self.destination.clone(),
                None,
                self.error("destinationId"),
            ))
            .child(form::item(file_label, self.file.clone(), None, self.error("backupFile")))
            .child(form::item(
                form::label("Database Name"),
                if locked_name {
                    form::disabled_input(form::value(&self.database_name, cx), false).into_any_element()
                } else {
                    form::input(&self.database_name).into_any_element()
                },
                None,
                self.error("databaseName"),
            ))
            .when(compose, |el| {
                el.child(form::item(
                    form::label("Database Type"),
                    select_field::select(&self.database_type, "Select database type"),
                    None,
                    None,
                ))
                    .child(form::item(
                        form::label("Service Name"),
                        div()
                            .flex()
                            .gap_2()
                            .child(div().flex_1().child(select_field::select(&self.service_name, "Select a service name")))
                            .child(tooltip_button(
                                "restore-services-fetch",
                                "Fetch: Will clone the repository and load the services",
                                Button::new("restore-services-fetch-button")
                                    .variant(Variant::Secondary)
                                    .loading(self.loading_services)
                                    .on_click(cx.listener(|this, _, window, cx| this.load_services("fetch", window, cx)))
                                    .child(icon(Lucide::RefreshCw).text_color(color::muted_foreground())),
                            ))
                            .child(tooltip_button(
                                "restore-services-cache",
                                "Cache: If you previously deployed this compose, it will read the services from the last deployment/fetch from the repository",
                                Button::new("restore-services-cache-button")
                                    .variant(Variant::Secondary)
                                    .loading(self.loading_services)
                                    .on_click(cx.listener(|this, _, window, cx| this.load_services("cache", window, cx)))
                                    .child(icon(Lucide::DatabaseZap).text_color(color::muted_foreground())),
                            )),
                        None,
                        self.error("serviceName"),
                    ))
            })
            .children(metadata)
            .child(
                div().flex().justify_end().pt_2().child(
                    Button::new("submit-restore")
                        .loading(self.deploying.is_some())
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child("Restore"),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::format_bytes;

    #[test]
    fn bytes_like_dokploy() {
        assert_eq!(format_bytes(0), "0 Bytes");
        assert_eq!(format_bytes(512), "512 Bytes");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(1024 * 1024 * 12), "12 MB");
    }
}
