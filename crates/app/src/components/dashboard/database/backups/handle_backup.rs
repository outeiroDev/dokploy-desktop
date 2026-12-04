//! ≈ `components/dashboard/database/backups/handle-backup.tsx`: diálogo para crear ou
//! editar un backup programado (de base de datos ou dun servizo dun compose).

use std::rc::Rc;

use dokploy_api::routers::{backup, compose, destination};
use dokploy_api::schema::backups::{Backup, BackupInput};
use dokploy_api::schema::destination::Destination;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Value, json};

use crate::components::dashboard::application::schedules::handle_schedules::COMMON_CRON_EXPRESSIONS;
use crate::components::dashboard::shared::combobox::{ComboItem, Combobox, ComboboxEvent};
use crate::components::dashboard::shared::form;
use crate::components::dashboard::shared::select_field::{self, State as SelectState};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::components::ui::switch::switch;
use crate::globals::{color, radius};
use crate::utils::api;

/// Ancho útil do diálogo (`sm:max-w-2xl` menos o padding).
const WIDTH: f32 = 624.;

/// `<SelectItem>` dos tipos de base de datos dun compose.
pub const COMPOSE_DATABASE_TYPES: [(&str, &str); 4] = [
    ("postgres", "PostgreSQL"),
    ("mariadb", "MariaDB"),
    ("mysql", "MySQL"),
    ("mongo", "MongoDB"),
];

/// As props de `<HandleBackup>`.
#[derive(Clone)]
pub struct Props {
    /// Id do servizo (`postgresId`, `composeId`...). `None` ao editar dende a lista.
    pub id: Option<String>,
    pub backup_id: Option<String>,
    /// `postgres` | `mariadb` | `mysql` | `mongo` | `libsql` | `web-server`
    pub database_type: String,
    /// `database` | `compose`
    pub backup_type: String,
}

pub type OnSaved = Rc<dyn Fn(&mut App)>;

/// `<DialogTrigger>`: "Create Backup" ou o lapis de editar.
pub fn trigger(id: impl Into<ElementId>, props: Props, on_saved: OnSaved) -> Button {
    let editing = props.backup_id.is_some();
    let button = Button::new(id).on_click(move |_, window, cx| open(props.clone(), on_saved.clone(), window, cx));
    if editing {
        button
            .variant(Variant::Ghost)
            .size(Size::IconSm)
            .size_8()
            .child(icon(Lucide::SquarePen).size_3p5().text_color(color::primary()))
    } else {
        button.child(icon(Lucide::Plus)).child("Create Backup")
    }
}

pub fn open(props: Props, on_saved: OnSaved, window: &mut Window, cx: &mut App) {
    let editing = props.backup_id.is_some();
    let view = cx.new(|cx| HandleBackup::new(props, on_saved, window, cx));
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
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(if editing { "Update Backup" } else { "Create Backup" }),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child(if editing { "Update a backup" } else { "Add a new backup" }),
                    ),
            )
            .child(
                div()
                    .id("handle-backup-scroll")
                    .max_h(window.viewport_size().height * 0.75)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}

struct Metadata {
    user: Entity<InputState>,
    password: Entity<InputState>,
    root_password: Entity<InputState>,
}

pub struct HandleBackup {
    props: Props,
    on_saved: OnSaved,
    destinations: Option<Vec<Destination>>,
    /// `backup.one` al editar.
    backup: Option<Backup>,
    database_type: Entity<SelectState>,
    destination: Entity<Combobox>,
    service_name: Entity<SelectState>,
    services_error: Option<SharedString>,
    loading_services: bool,
    cache_type: &'static str,
    database: Entity<InputState>,
    preset: Entity<SelectState>,
    schedule: Entity<InputState>,
    prefix: Entity<InputState>,
    custom_name: Entity<InputState>,
    keep_latest: Entity<InputState>,
    enabled: bool,
    include_encryption_key: bool,
    metadata: Metadata,
    errors: Vec<(&'static str, &'static str)>,
    pending: bool,
    _subs: Vec<Subscription>,
}

/// `customName`: máx. 100, `/^([a-zA-Z0-9][a-zA-Z0-9._-]*)?$/`.
pub fn validate_custom_name(name: &str) -> Option<&'static str> {
    let name = name.trim();
    if name.chars().count() > 100 {
        return Some("Custom name must be 100 characters or less");
    }
    let mut chars = name.chars();
    let valid = match chars.next() {
        None => true,
        Some(first) => {
            first.is_ascii_alphanumeric() && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        }
    };
    (!valid).then_some(
        "Must start with a letter or number; only letters, numbers, dots, hyphens and underscores are allowed",
    )
}

impl HandleBackup {
    fn new(props: Props, on_saved: OnSaved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let compose = props.backup_type == "compose";
        let default_database = match props.database_type.as_str() {
            "web-server" => "dokploy",
            "libsql" => "iku.db",
            _ => "",
        };
        let input = |placeholder: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let database_type = select_field::state(
            if compose { "" } else { props.database_type.as_str() },
            COMPOSE_DATABASE_TYPES,
            window,
            cx,
        );
        let destination = cx.new(|cx| {
            let mut c = Combobox::new(
                "Select Destination",
                "Search Destination...",
                "No destinations found.",
                WIDTH,
                true,
                window,
                cx,
            );
            c.set_loading(Some("Loading Destinations...."), cx);
            c
        });
        let service_name = select_field::state("", [("none", "Empty")], window, cx);
        let database = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("dokploy")
                .default_value(default_database)
        });
        let presets: Vec<(&str, String)> = COMMON_CRON_EXPRESSIONS
            .iter()
            .map(|(label, value)| {
                let title = if *value == "custom" { label.to_string() } else { format!("{label} ({value})") };
                (*value, title)
            })
            .collect();
        let preset = select_field::state("", presets, window, cx);
        let schedule = input("Custom cron expression (e.g., 0 0 * * *)", window, cx);
        let prefix = cx.new(|cx| InputState::new(window, cx).placeholder("dokploy/").default_value("/"));
        let custom_name = input("my-backup", window, cx);
        let keep_latest = input("keeps all the backups if left empty", window, cx);
        let metadata = Metadata {
            user: input("", window, cx),
            password: cx.new(|cx| InputState::new(window, cx).masked(true).placeholder("••••••••")),
            root_password: cx.new(|cx| InputState::new(window, cx).masked(true).placeholder("••••••••")),
        };

        let subs = vec![
            // Escoller unha predefinida enche a expresión (Custom a baleira).
            cx.subscribe_in(&preset, window, |this, _, event: &select_field::Event, window, cx| {
                let select_field::Event::Confirm(value) = event;
                let value = value.clone().unwrap_or_default();
                let next = if value == "custom" { String::new() } else { value };
                this.schedule.update(cx, |s, cx| s.set_value(next, window, cx));
            }),
            // Escribir unha expresión marca a predefinida que coincide, ou Custom.
            cx.subscribe_in(&schedule, window, |this, input, e: &InputEvent, window, cx| {
                if matches!(e, InputEvent::Change) {
                    let value = input.read(cx).value().to_string();
                    let matched = COMMON_CRON_EXPRESSIONS
                        .iter()
                        .find(|(_, v)| *v == value)
                        .map_or("custom", |(_, v)| v);
                    select_field::set_value(&this.preset, matched, window, cx);
                }
            }),
            cx.subscribe_in(&database_type, window, |this, _, _: &select_field::Event, window, cx| {
                // `form.setValue("metadata", {})`
                for state in [&this.metadata.user, &this.metadata.password, &this.metadata.root_password] {
                    state.update(cx, |s, cx| s.set_value("", window, cx));
                }
                this.update_user_placeholder(window, cx);
                cx.notify();
            }),
            cx.subscribe(&destination, |_, _, _: &ComboboxEvent, cx| cx.notify()),
        ];

        let mut this = Self {
            props,
            on_saved,
            destinations: None,
            backup: None,
            database_type,
            destination,
            service_name,
            services_error: None,
            loading_services: false,
            cache_type: "cache",
            database,
            preset,
            schedule,
            prefix,
            custom_name,
            keep_latest,
            enabled: true,
            include_encryption_key: true,
            metadata,
            errors: Vec::new(),
            pending: false,
            _subs: subs,
        };
        this.load(window, cx);
        this.update_user_placeholder(window, cx);
        this
    }

    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let destinations = api::call(cx, |c| async move { destination::all(&c).await });
        cx.spawn(async move |this, cx| {
            let list = destinations.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                let items = list
                    .iter()
                    .map(|d| ComboItem {
                        value: d.destination_id.clone().into(),
                        label: d.name.clone().into(),
                        ..Default::default()
                    })
                    .collect();
                this.destination.update(cx, |c, cx| {
                    c.set_items(items, cx);
                    c.set_loading(None, cx);
                });
                this.destinations = Some(list);
                cx.notify();
            })
            .ok();
        })
        .detach();

        if let Some(backup_id) = self.props.backup_id.clone() {
            let request = api::call(cx, move |c| async move { backup::one(&c, &backup_id).await });
            cx.spawn_in(window, async move |this, cx| {
                if let Ok(b) = request.await {
                    this.update_in(cx, |this, window, cx| this.fill(b, window, cx)).ok();
                }
            })
            .detach();
        }
    }

    /// `form.reset(backup)`
    fn fill(&mut self, b: Backup, window: &mut Window, cx: &mut Context<Self>) {
        let set = |state: &Entity<InputState>, value: String, window: &mut Window, cx: &mut Context<Self>| {
            state.update(cx, |s, cx| s.set_value(value, window, cx));
        };
        if !b.database.is_empty() {
            set(&self.database, b.database.clone(), window, cx);
        }
        self.destination.update(cx, |c, cx| c.set_value(b.destination_id.clone(), cx));
        self.enabled = b.enabled.unwrap_or(true);
        self.include_encryption_key = b.include_encryption_key.unwrap_or(true);
        set(&self.prefix, b.prefix.clone(), window, cx);
        set(&self.custom_name, b.custom_name.clone().unwrap_or_default(), window, cx);
        set(&self.schedule, b.schedule.clone(), window, cx);
        set(
            &self.keep_latest,
            b.keep_latest_count.map(|n| n.to_string()).unwrap_or_default(),
            window,
            cx,
        );
        if !b.database_type.is_empty() {
            let kind = b.database_type.clone();
            select_field::set_value(&self.database_type, &kind, window, cx);
        }
        if let Some(service) = b.service_name.clone() {
            select_field::set_options(&self.service_name, [(service.clone(), service.clone())], window, cx);
            select_field::set_value(&self.service_name, &service, window, cx);
        }
        if let Some(meta) = b.metadata.as_ref() {
            let get = |db: &str, key: &str| {
                meta.get(db).and_then(|m| m.get(key)).and_then(Value::as_str).unwrap_or_default().to_string()
            };
            let kind = b.database_type.as_str();
            set(&self.metadata.user, get(kind, "databaseUser"), window, cx);
            set(&self.metadata.password, get(kind, "databasePassword"), window, cx);
            set(&self.metadata.root_password, get("mysql", "databaseRootPassword"), window, cx);
        }
        self.backup = Some(b);
        self.update_user_placeholder(window, cx);
        cx.notify();
    }

    /// O `placeholder` de "Database User" depende do tipo (`postgres`, `mariadb`, `mongo`).
    fn update_user_placeholder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let kind = select_field::value(&self.database_type, cx);
        self.metadata
            .user
            .update(cx, |s, cx| s.set_placeholder(kind, window, cx));
    }

    /// Os botóns Fetch / Cache: `compose.loadServices({ composeId, type })`.
    fn load_services(&mut self, cache_type: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let compose_id = self
            .backup
            .as_ref()
            .and_then(|b| b.compose_id.clone())
            .or_else(|| self.props.id.clone())
            .unwrap_or_default();
        self.cache_type = cache_type;
        self.loading_services = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { compose::load_services(&c, &compose_id, cache_type).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.loading_services = false;
                match result {
                    Ok(services) => {
                        this.services_error = None;
                        let options: Vec<(String, String)> = if services.is_empty() {
                            vec![("none".into(), "Empty".into())]
                        } else {
                            services.iter().map(|s| (s.clone(), s.clone())).collect()
                        };
                        select_field::set_options(&this.service_name, options, window, cx);
                    }
                    Err(err) => {
                        this.services_error = Some(
                            crate::components::dashboard::shared::show_external_credentials::api_message(&err)
                                .unwrap_or_else(|| format!("{err:#}"))
                                .into(),
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn error(&self, key: &str) -> Option<SharedString> {
        self.errors.iter().find(|(k, _)| *k == key).map(|(_, e)| SharedString::from(*e))
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let compose = self.props.backup_type == "compose";
        let v = |s: &Entity<InputState>, cx: &App| form::value(s, cx);
        let destination_id = self.destination.read(cx).value().to_string();
        let schedule = v(&self.schedule, cx);
        let prefix = v(&self.prefix, cx);
        let custom_name = v(&self.custom_name, cx).trim().to_string();
        let database = v(&self.database, cx);
        let form_type = select_field::value(&self.database_type, cx);
        let service_name = Some(select_field::value(&self.service_name, cx)).filter(|s| !s.is_empty() && s != "none");
        let (user, password, root) = (
            v(&self.metadata.user, cx),
            v(&self.metadata.password, cx),
            v(&self.metadata.root_password, cx),
        );

        let mut errors = Vec::new();
        if destination_id.is_empty() {
            errors.push(("destinationId", "Destination required"));
        }
        if schedule.is_empty() {
            errors.push(("schedule", "Schedule (Cron) required"));
        }
        if prefix.is_empty() {
            errors.push(("prefix", "Prefix required"));
        }
        if let Some(e) = validate_custom_name(&custom_name) {
            errors.push(("customName", e));
        }
        if database.is_empty() {
            errors.push(("database", "Database required"));
        }
        if compose {
            if form_type.is_empty() {
                errors.push(("databaseType", "Database type is required for compose backups"));
            }
            if service_name.is_none() {
                errors.push(("serviceName", "Service name is required for compose backups"));
            }
            match form_type.as_str() {
                "postgres" if user.is_empty() => errors.push(("user", "Database user is required for PostgreSQL")),
                "mariadb" | "mongo" => {
                    let name = if form_type == "mariadb" { "MariaDB" } else { "MongoDB" };
                    if user.is_empty() {
                        errors.push((
                            "user",
                            if name == "MariaDB" {
                                "Database user is required for MariaDB"
                            } else {
                                "Database user is required for MongoDB"
                            },
                        ));
                    }
                    if password.is_empty() {
                        errors.push((
                            "password",
                            if name == "MariaDB" {
                                "Database password is required for MariaDB"
                            } else {
                                "Database password is required for MongoDB"
                            },
                        ));
                    }
                }
                "mysql" if root.is_empty() => errors.push(("rootPassword", "Root password is required for MySQL")),
                _ => {}
            }
        }
        self.errors = errors;
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }

        // `metadata` só co tipo escollido (como o formulario de Dokploy).
        let metadata = if compose {
            match form_type.as_str() {
                "postgres" => json!({ "postgres": { "databaseUser": user } }),
                "mariadb" => json!({ "mariadb": { "databaseUser": user, "databasePassword": password } }),
                "mongo" => json!({ "mongo": { "databaseUser": user, "databasePassword": password } }),
                "mysql" => json!({ "mysql": { "databaseRootPassword": root } }),
                _ => json!({}),
            }
        } else {
            self.backup.as_ref().and_then(|b| b.metadata.clone()).unwrap_or_else(|| json!({}))
        };
        let database_type = if form_type.is_empty() { self.props.database_type.clone() } else { form_type };
        let id = self.props.id.clone();
        let by = |kind: &str| (self.props.backup_type != "compose" && self.props.database_type == kind).then(|| id.clone()).flatten();
        let input = BackupInput {
            backup_id: self.props.backup_id.clone(),
            destination_id,
            prefix,
            custom_name,
            schedule,
            enabled: self.enabled,
            include_encryption_key: self.include_encryption_key,
            database,
            keep_latest_count: v(&self.keep_latest, cx).trim().parse::<i64>().ok(),
            database_type,
            service_name,
            backup_type: self.props.backup_type.clone(),
            metadata,
            compose_id: compose.then(|| id.clone()).flatten(),
            postgres_id: by("postgres"),
            mariadb_id: by("mariadb"),
            mysql_id: by("mysql"),
            mongo_id: by("mongo"),
            libsql_id: by("libsql"),
            user_id: by("web-server"),
        };
        let editing = self.props.backup_id.is_some();
        self.pending = true;
        cx.notify();
        let request = api::call(cx, move |c| async move {
            if editing { backup::update(&c, &input).await } else { backup::create(&c, &input).await }
        });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success(if editing { "Backup Updated" } else { "Backup Created" }, None, cx);
                        (this.on_saved)(cx);
                        cx.defer(|cx| {
                            if let Some(window) = cx.active_window() {
                                window.update(cx, |_, window, cx| window.close_dialog(cx)).ok();
                            }
                        });
                    }
                    Err(_) => {
                        sonner::error(
                            if editing { "Error updating a backup" } else { "Error creating a backup" },
                            cx,
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn text_field(
        &self,
        key: &'static str,
        label: &'static str,
        state: &Entity<InputState>,
        desc: Option<&'static str>,
    ) -> Div {
        form::item(form::label(label), form::input(state), desc, self.error(key))
    }
}

/// Botón secundario cun tooltip (`Fetch` / `Cache` dos servizos dun compose).
fn tooltip_button(id: &'static str, text: &'static str, button: Button) -> Stateful<Div> {
    div()
        .id(id)
        .tooltip(move |window, cx| Tooltip::new(text).build(window, cx))
        .child(button)
}

impl Render for HandleBackup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let compose = self.props.backup_type == "compose";
        let web_server = self.props.database_type == "web-server";
        let locked_database = web_server || self.props.database_type == "libsql";
        let editing = self.props.backup_id.is_some();
        let selected = self.destination.read(cx).value().to_string();
        let encrypted = self
            .destinations
            .as_ref()
            .and_then(|list| list.iter().find(|d| d.destination_id == selected))
            .is_some_and(|d| d.encryption_enabled);
        let form_type = select_field::value(&self.database_type, cx);

        let services = compose.then(|| {
            div().flex().flex_row().items_end().w_full().gap_4().child(form::item(
                form::label("Service Name"),
                div()
                    .flex()
                    .gap_2()
                    .child(div().flex_1().child(select_field::select(&self.service_name, "Select a service name")))
                    .child(tooltip_button(
                        "services-fetch",
                        "Fetch: Will clone the repository and load the services",
                        Button::new("services-fetch-button")
                            .variant(Variant::Secondary)
                            .loading(self.loading_services)
                            .on_click(cx.listener(|this, _, window, cx| this.load_services("fetch", window, cx)))
                            .child(icon(Lucide::RefreshCw).text_color(color::muted_foreground())),
                    ))
                    .child(tooltip_button(
                        "services-cache",
                        "Cache: If you previously deployed this compose, it will read the services from the last deployment/fetch from the repository",
                        Button::new("services-cache-button")
                            .variant(Variant::Secondary)
                            .loading(self.loading_services)
                            .on_click(cx.listener(|this, _, window, cx| this.load_services("cache", window, cx)))
                            .child(icon(Lucide::DatabaseZap).text_color(color::muted_foreground())),
                    )),
                None,
                self.error("serviceName"),
            ).w_full())
        });

        let schedule_label = div()
            .id("schedule-info")
            .flex()
            .items_center()
            .gap_2()
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .child("Schedule")
            .child(icon(Lucide::Info).text_color(color::muted_foreground()))
            .tooltip(|window, cx| {
                Tooltip::new(
                    "Cron expression format: minute hour day month weekday\nExample: 0 0 * * * (daily at midnight)",
                )
                .build(window, cx)
            });

        let metadata = compose.then(|| {
            let user = || {
                form::item(form::label("Database User"), form::input(&self.metadata.user), None, self.error("user"))
            };
            let password = || {
                form::item(
                    form::label("Database Password"),
                    form::input(&self.metadata.password),
                    None,
                    self.error("password"),
                )
            };
            match form_type.as_str() {
                "postgres" => div().child(user()),
                "mariadb" | "mongo" => div().flex().flex_col().gap_4().child(user()).child(password()),
                "mysql" => div().child(form::item(
                    form::label("Root Password"),
                    form::input(&self.metadata.root_password),
                    None,
                    self.error("rootPassword"),
                )),
                _ => div(),
            }
        });

        let enabled_row = |id: &'static str,
                           title: &'static str,
                           desc: &'static str,
                           checked: bool,
                           on: fn(&mut Self),
                           cx: &mut Context<Self>| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_4()
                .rounded(radius::lg())
                .border_1()
                .border_color(color::border())
                .p_3()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(form::label(title))
                        .child(form::description(desc)),
                )
                .child(switch(id, checked, false, cx.listener(move |this, _, _, cx| {
                    on(this);
                    cx.notify();
                })))
        };
        let enabled = enabled_row(
            "backup-enabled",
            "Enabled",
            "Enable or disable the backup",
            self.enabled,
            |this| this.enabled = !this.enabled,
            cx,
        );
        let encryption_key = web_server.then(|| {
            enabled_row(
                "backup-include-key",
                "Include encryption key",
                "Stores the encryption key inside the backup so environment variables can be restored on a new server. Anyone with access to the backup file can decrypt them.",
                self.include_encryption_key,
                |this| this.include_encryption_key = !this.include_encryption_key,
                cx,
            )
        });

        div()
            .flex()
            .flex_col()
            .gap_4()
            .pr_1()
            .when_some(self.services_error.clone(), |el, e| el.child(alert_block(AlertType::Warning, e)))
            .when(compose, |el| {
                el.child(form::item(
                    form::label("Database Type"),
                    select_field::select(&self.database_type, "Select a database type"),
                    None,
                    self.error("databaseType"),
                ))
            })
            .child(form::item(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child("Destination")
                    .when(encrypted, |el| {
                        el.child(
                            badge(BadgeVariant::Outline, "Encrypted")
                                .child(icon(Lucide::Lock).size_3()),
                        )
                    }),
                self.destination.clone(),
                None,
                self.error("destinationId"),
            ))
            .when(web_server && encrypted, |el| {
                el.child(alert_block(
                    AlertType::Info,
                    "The encryption key is stored in the Dokploy database, which is inside this backup. To restore it on a new installation, create a destination with the key you saved outside Dokploy.",
                ))
            })
            .children(services)
            .child(form::item(
                form::label("Database"),
                if locked_database {
                    form::disabled_input(form::value(&self.database, cx), false).into_any_element()
                } else {
                    form::input(&self.database).into_any_element()
                },
                None,
                self.error("database"),
            ))
            .child(form::item(
                schedule_label,
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(select_field::select(&self.preset, "Select a predefined schedule"))
                    .child(form::input(&self.schedule)),
                Some("Choose a predefined schedule or enter a custom cron expression"),
                self.error("schedule"),
            ))
            .child(self.text_field(
                "prefix",
                "Prefix Destination",
                &self.prefix,
                Some("Path in your bucket where backups are stored. Each service gets its own folder inside it."),
            ))
            .child(self.text_field(
                "customName",
                "Custom File Name",
                &self.custom_name,
                Some("Optional. Added before the automatically generated timestamp, e.g. \"...-my-backup-2026-08-03T20-58-22-123Z.sql.gz\". Only letters, numbers, dots, hyphens and underscores are allowed."),
            ))
            .child(self.text_field(
                "keepLatestCount",
                "Keep the latest",
                &self.keep_latest,
                Some("Optional. If provided, only keeps the latest N backups in the cloud."),
            ))
            .child(enabled)
            .children(encryption_key)
            .children(metadata)
            .child(
                div().flex().justify_end().pt_2().child(
                    Button::new("submit-backup")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, _, cx| this.submit(cx)))
                        .child(if editing { "Update" } else { "Create" }),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::validate_custom_name;

    #[test]
    fn custom_name_schema() {
        assert_eq!(validate_custom_name(""), None);
        assert_eq!(validate_custom_name("my-backup_1.v2"), None);
        assert!(validate_custom_name("-bad").is_some());
        assert!(validate_custom_name("with space").is_some());
        assert!(validate_custom_name(&"a".repeat(101)).is_some());
    }
}
