//! ≈ `components/dashboard/project/add-database.tsx`: diálogo "Databases"
//! (PostgreSQL, MongoDB, MariaDB, MySQL, Redis e libSQL).

use dokploy_api::routers;
use dokploy_api::schema::{ServerOption, ServiceKind};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Value, json};

use crate::components::dashboard::project::server_choice::{self, HasServerChoice, ServerChoice};
use crate::components::dashboard::projects::handle_project::OnSaved;
use crate::components::dashboard::shared::form_select::{FormSelect, FormSelectEvent, SelectOption};
use crate::components::icons::data_tools_icons::db_engine_icon;
use crate::components::ui::button::Button;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{dialog, form, sonner, switch};
use crate::globals::{color, radius};
use crate::utils::{api, schema, slug};

/// `databasesMap`, na orde de Dokploy.
const DATABASES: [(ServiceKind, &str); 6] = [
    (ServiceKind::Postgres, "PostgreSQL"),
    (ServiceKind::Mongo, "MongoDB"),
    (ServiceKind::Mariadb, "MariaDB"),
    (ServiceKind::Mysql, "MySQL"),
    (ServiceKind::Redis, "Redis"),
    (ServiceKind::Libsql, "libSQL"),
];

/// `dockerImageDefaultPlaceholder`
fn default_image(kind: ServiceKind) -> &'static str {
    match kind {
        ServiceKind::Mongo => "mongo:8",
        ServiceKind::Libsql => "ghcr.io/tursodatabase/libsql-server:v0.24.32",
        ServiceKind::Mariadb => "mariadb:11",
        ServiceKind::Mysql => "mysql:8",
        ServiceKind::Redis => "redis:8",
        _ => "postgres:18",
    }
}

/// `databasesUserDefaultPlaceholder`
fn default_user(kind: ServiceKind) -> &'static str {
    match kind {
        ServiceKind::Libsql => "libsql",
        ServiceKind::Mariadb => "mariadb",
        ServiceKind::Mongo => "mongo",
        ServiceKind::Mysql => "mysql",
        _ => "postgres",
    }
}

const PASSWORD_MESSAGE: &str = "Password contains invalid characters. Please avoid: $ ! ' \" \\ / and space characters for database compatibility";

/// `/^[a-zA-Z0-9@#%^&*()_+\-=[\]{}|;:,.<>?~`]*$/`
fn valid_password(p: &str) -> bool {
    p.chars().all(|c| c.is_ascii_alphanumeric() || "@#%^&*()_+-=[]{}|;:,.<>?~`".contains(c))
}

pub struct AddDatabase {
    environment_id: String,
    slug: String,
    kind: ServiceKind,
    name: Entity<InputState>,
    app_name: Entity<InputState>,
    description: Entity<TextareaState>,
    database_name: Entity<InputState>,
    database_user: Entity<InputState>,
    password: Entity<InputState>,
    root_password: Entity<InputState>,
    docker_image: Entity<InputState>,
    sqld_node: Entity<FormSelect>,
    sqld_primary_url: Entity<InputState>,
    namespaces: Entity<FormSelect>,
    replica_sets: bool,
    server: Entity<FormSelect>,
    has_servers: bool,
    errors: Vec<(&'static str, SharedString)>,
    error: Option<SharedString>,
    pending: bool,
    on_created: OnSaved,
    _subs: Vec<Subscription>,
}

/// `DialogContent className="md:max-h-[90vh] sm:max-w-2xl"`
pub fn open(environment_id: String, project_name: String, on_created: OnSaved, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| AddDatabase::new(environment_id, &project_name, on_created, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog.w(px(672.)).title(dialog::header("Databases", None)).child(
            view.clone(),
        )
    });
}

impl HasServerChoice for AddDatabase {
    fn set_servers(&mut self, servers: Vec<ServerOption>, _show_local: bool, cx: &mut Context<Self>) {
        self.has_servers = !servers.is_empty();
        cx.notify();
    }
}

impl AddDatabase {
    fn new(environment_id: String, project_name: &str, on_created: OnSaved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let slug = slug::slugify(project_name);
        let input = |placeholder: &str, window: &mut Window, cx: &mut Context<Self>| {
            let placeholder = placeholder.to_string();
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let name = input("Name", window, cx);
        let app_name = cx.new(|cx| InputState::new(window, cx).placeholder("my-app").default_value(format!("{slug}-")));
        let description = cx.new(|cx| TextareaState::new(window, cx).placeholder("Description").rows(4));
        let database_name = input("Database Name", window, cx);
        let database_user = input("Default postgres", window, cx);
        let password = cx.new(|cx| InputState::new(window, cx).placeholder("******************").masked(true));
        let root_password = cx.new(|cx| InputState::new(window, cx).placeholder("******************").masked(true));
        let docker_image = input(&format!("Default {}", default_image(ServiceKind::Postgres)), window, cx);
        let sqld_node = cx.new(|_| {
            FormSelect::new("primary").with_options(
                vec![SelectOption::new("primary", "Primary"), SelectOption::new("replica", "Replica")],
                "primary",
            )
        });
        let sqld_primary_url = input("https://<host>:<port>", window, cx);
        let namespaces = cx.new(|_| {
            FormSelect::new("false").with_options(
                vec![SelectOption::new("false", "False"), SelectOption::new("true", "True")],
                "false",
            )
        });
        let server = ServerChoice::load(false, window, cx);
        let subs = vec![
            cx.subscribe_in(&name, window, |this: &mut Self, input, e: &InputEvent, window, cx| {
                if matches!(e, InputEvent::Change) {
                    let value = format!("{}-{}", this.slug, slug::slugify(&input.read(cx).value()));
                    this.app_name.update(cx, |s, cx| s.set_value(value, window, cx));
                }
            }),
            cx.subscribe(&sqld_node, |_, _, _: &FormSelectEvent, cx| cx.notify()),
        ];
        Self {
            environment_id,
            slug,
            kind: ServiceKind::Postgres,
            name,
            app_name,
            description,
            database_name,
            database_user,
            password,
            root_password,
            docker_image,
            sqld_node,
            sqld_primary_url,
            namespaces,
            replica_sets: false,
            server,
            has_servers: false,
            errors: Vec::new(),
            error: None,
            pending: false,
            on_created,
            _subs: subs,
        }
    }

    fn set_kind(&mut self, kind: ServiceKind, window: &mut Window, cx: &mut Context<Self>) {
        self.kind = kind;
        self.error = None;
        let user = format!("Default {}", default_user(kind));
        let image = format!("Default {}", default_image(kind));
        self.database_user.update(cx, |s, cx| s.set_placeholder(user, window, cx));
        self.docker_image.update(cx, |s, cx| s.set_placeholder(image, window, cx));
        cx.notify();
    }

    fn error_for(&self, key: &str) -> Option<SharedString> {
        self.errors.iter().find(|(k, _)| *k == key).map(|(_, e)| e.clone())
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let text = |i: &Entity<InputState>, cx: &App| i.read(cx).value().to_string();
        let kind = self.kind;
        let name = text(&self.name, cx);
        let app_name = text(&self.app_name, cx);
        let password = text(&self.password, cx);
        let root_password = text(&self.root_password, cx);
        let primary_url = text(&self.sqld_primary_url, cx);
        let node = self.sqld_node.read(cx).value().to_string();

        self.errors.clear();
        if name.is_empty() {
            self.errors.push(("name", "Name required".into()));
        }
        if let Err(e) = schema::validate_app_name(&app_name) {
            self.errors.push(("appName", e.into()));
        }
        if !valid_password(&password) {
            self.errors.push(("databasePassword", PASSWORD_MESSAGE.into()));
        }
        if matches!(kind, ServiceKind::Mariadb | ServiceKind::Mysql) && !valid_password(&root_password) {
            self.errors.push(("databaseRootPassword", PASSWORD_MESSAGE.into()));
        }
        if kind == ServiceKind::Libsql {
            if node == "replica" && primary_url.is_empty() {
                self.errors
                    .push(("sqldPrimaryUrl", "sqldPrimaryUrl is required when sqldNode is 'replica'.".into()));
            }
            if node != "replica" && !primary_url.is_empty() {
                self.errors.push((
                    "sqldPrimaryUrl",
                    "sqldPrimaryUrl should not be provided when sqldNode is not 'replica'.".into(),
                ));
            }
        }
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }

        let image = text(&self.docker_image, cx);
        let user = text(&self.database_user, cx);
        let db_name = text(&self.database_name, cx);
        let or = |v: String, d: &str| if v.is_empty() { d.to_string() } else { v };
        let server_id = server_choice::server_id(&self.server, cx).map_or(Value::Null, Value::from);
        let mut input = json!({
            "name": name,
            "appName": app_name,
            "dockerImage": or(image, default_image(kind)),
            "serverId": server_id,
            "environmentId": self.environment_id,
            "description": self.description.read(cx).value().to_string(),
            "databasePassword": password,
        });
        let extra = match kind {
            ServiceKind::Libsql => json!({
                "sqldNode": node,
                "sqldPrimaryUrl": if primary_url.is_empty() { Value::Null } else { primary_url.into() },
                "enableNamespaces": self.namespaces.read(cx).value() == "true",
                "databaseUser": or(user, default_user(kind)),
            }),
            ServiceKind::Mariadb | ServiceKind::Mysql => json!({
                "databaseRootPassword": root_password,
                "databaseName": or(db_name, kind.router()),
                "databaseUser": or(user, default_user(kind)),
            }),
            ServiceKind::Mongo => json!({
                "databaseUser": or(user, default_user(kind)),
                "replicaSets": self.replica_sets,
            }),
            ServiceKind::Postgres => json!({
                "databaseName": or(db_name, "postgres"),
                "databaseUser": or(user, default_user(kind)),
            }),
            _ => json!({}),
        };
        if let (Some(base), Some(extra)) = (input.as_object_mut(), extra.as_object()) {
            base.extend(extra.clone());
        }

        self.pending = true;
        self.error = None;
        cx.notify();
        let request = api::call(cx, move |c| async move { routers::create(&c, kind, &input).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(_) => {
                        sonner::success("Database Created", None, cx);
                        window.close_dialog(cx);
                        (this.on_created)(window, cx);
                    }
                    Err(err) => {
                        this.error = Some(api::error_message(&err).into());
                        sonner::error("Error creating a database", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `RadioGroup` coas seis tarxetas de bases de datos.
    fn database_grid(&self, cx: &mut Context<Self>) -> Div {
        let tiles: Vec<AnyElement> = DATABASES
            .iter()
            .map(|(kind, label)| {
                let kind = *kind;
                let checked = self.kind == kind;
                // Os logos miden 40px (`libsql`: `size-10`).
                let size = px(40.);
                div()
                    .id(SharedString::from(format!("db-{}", kind.router())))
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .p_4()
                    .rounded(radius::md())
                    .border_2()
                    .border_color(if checked { color::primary() } else { color::muted() })
                    .bg(color::card())
                    .hover(|s| s.bg(color::secondary()))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, window, cx| this.set_kind(kind, window, cx)))
                    .children(db_engine_icon(kind.router(), size))
                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(*label))
                    .into_any_element()
            })
            .collect();
        let mut rows = Vec::new();
        let mut it = tiles.into_iter();
        loop {
            let row: Vec<AnyElement> = it.by_ref().take(3).collect();
            if row.is_empty() {
                break;
            }
            rows.push(div().flex().gap_4().children(row));
        }
        div().flex().flex_col().gap_4().children(rows)
    }
}

impl Render for AddDatabase {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kind = self.kind;
        let is_replica = self.sqld_node.read(cx).value() == "replica";
        let replica_sets = self.replica_sets;
        div()
            .flex()
            .flex_col()
            .gap_8()
            .pr_1()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(form::label("Select a database").text_color(color::muted_foreground()))
                    .child(self.database_grid(cx))
                    .when_some(self.error.clone(), |el, e| {
                        el.child(
                            div()
                                .flex()
                                .gap_4()
                                .p_2()
                                .rounded(radius::lg())
                                .bg(color::red_950())
                                .text_color(color::red_400())
                                .child(icon(Lucide::TriangleAlert))
                                .child(div().text_sm().child(e)),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Fill the next fields."))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(form::field(form::label("Name"), Input::new(&self.name).h_10(), None, self.error_for("name")))
                            .when(self.has_servers, |el| {
                                el.child(form::field(form::label("Select a Server"), self.server.clone(), None, None))
                            })
                            .child(form::field(
                                form::label_with_help(
                                    "db-app-name-help",
                                    "App Name",
                                    "This will be the name of the Docker Swarm service",
                                ),
                                Input::new(&self.app_name).h_10(),
                                None,
                                self.error_for("appName"),
                            ))
                            .child(form::field(
                                form::label("Description"),
                                Textarea::new(&self.description).h_24(),
                                None,
                                None,
                            ))
                            .when(matches!(kind, ServiceKind::Mariadb | ServiceKind::Mysql | ServiceKind::Postgres), |el| {
                                el.child(form::field(
                                    form::label("Database Name"),
                                    Input::new(&self.database_name).h_10(),
                                    None,
                                    None,
                                ))
                            })
                            .when(kind == ServiceKind::Libsql, |el| {
                                el.child(form::field(form::label("Sqld Node"), self.sqld_node.clone(), None, None))
                            })
                            .when(kind == ServiceKind::Libsql && is_replica, |el| {
                                el.child(form::field(
                                    form::label("Sqld Primary URL"),
                                    Input::new(&self.sqld_primary_url).h_10(),
                                    None,
                                    self.error_for("sqldPrimaryUrl"),
                                ))
                            })
                            .when(kind == ServiceKind::Libsql, |el| {
                                el.child(form::field(form::label("Enable Namespaces"), self.namespaces.clone(), None, None))
                            })
                            .when(kind != ServiceKind::Redis, |el| {
                                el.child(form::field(
                                    form::label("Database User"),
                                    Input::new(&self.database_user).h_10(),
                                    None,
                                    None,
                                ))
                            })
                            .child(form::field(
                                form::label("Database Password"),
                                form::password_input("generate-db-password", &self.password),
                                None,
                                self.error_for("databasePassword"),
                            ))
                            .when(matches!(kind, ServiceKind::Mariadb | ServiceKind::Mysql), |el| {
                                el.child(form::field(
                                    form::label("Database Root password"),
                                    form::password_input("generate-db-root-password", &self.root_password),
                                    None,
                                    self.error_for("databaseRootPassword"),
                                ))
                            })
                            .child(form::field(
                                form::label("Docker image"),
                                Input::new(&self.docker_image).h_10(),
                                None,
                                None,
                            ))
                            .when(kind == ServiceKind::Mongo, |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .p_3()
                                        .mt_4()
                                        .border_1()
                                        .border_color(color::border())
                                        .rounded(radius::lg())
                                        .child(form::label("Use Replica Sets"))
                                        .child(switch::switch(
                                            "replica-sets",
                                            replica_sets,
                                            false,
                                            cx.listener(|this, _, _, cx| {
                                                this.replica_sets = !this.replica_sets;
                                                cx.notify();
                                            }),
                                        )),
                                )
                            }),
                    ),
            )
            .child(
                div().flex().justify_end().child(
                    Button::new("create-database")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child("Create"),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::valid_password;

    #[test]
    fn password_charset() {
        assert!(valid_password("abcABC123@#%^&*()_+-=[]{}|;:,.<>?~`"));
        assert!(valid_password(""));
        for bad in ["a b", "a$b", "a!b", "a'b", "a\"b", "a\\b", "a/b"] {
            assert!(!valid_password(bad), "{bad}");
        }
    }
}
