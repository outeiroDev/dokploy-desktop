//! ≈ `components/dashboard/<db>/general/show-internal-<db>-credentials.tsx`: usuario, base
//! de datos, contrasinais (con cambio de contrasinal), porto, host e URL de conexión dentro
//! da rede de Docker. Os campos de cada motor son os do seu ficheiro en Dokploy.

use std::collections::HashSet;
use std::rc::Rc;

use dokploy_api::schema::{Database, ServiceKind};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::database::{self, DatabaseStore};
use crate::components::shared::toggle_visibility_input::toggle_visibility_input;
use crate::components::shared::update_database_password::{self, OnUpdate};
use crate::components::ui::select::disabled_select;
use crate::components::ui::{card, form, sonner};
use crate::globals::color;
use crate::utils::api;

pub struct ShowInternalCredentials {
    store: Entity<DatabaseStore>,
    /// Campos de contrasinal que se están a amosar (o ollo de `type="password"`).
    visible: HashSet<&'static str>,
    _sub: Subscription,
}

/// Porto interno do contedor.
pub fn internal_port(kind: ServiceKind) -> &'static str {
    match kind {
        ServiceKind::Postgres => "5432",
        ServiceKind::Mysql | ServiceKind::Mariadb => "3306",
        ServiceKind::Mongo => "27017",
        ServiceKind::Redis => "6379",
        _ => "8080",
    }
}

/// `Internal Connection URL` de cada motor.
pub fn internal_url(kind: ServiceKind, d: &Database) -> String {
    let user = d.database_user.as_deref().unwrap_or_default();
    let password = d.database_password.as_deref().unwrap_or_default();
    let db = d.database_name.as_deref().unwrap_or_default();
    let host = &d.app_name;
    match kind {
        ServiceKind::Postgres => format!("postgresql://{user}:{password}@{host}:5432/{db}"),
        ServiceKind::Mysql => format!("mysql://{user}:{password}@{host}:3306/{db}"),
        ServiceKind::Mariadb => format!("mariadb://{user}:{password}@{host}:3306/{db}"),
        ServiceKind::Mongo => format!(
            "mongodb://{user}:{password}@{host}:27017/?authSource=admin{}",
            if d.replica_sets.unwrap_or(false) { "" } else { "&directConnection=true" }
        ),
        ServiceKind::Redis => format!("redis://default:{password}@{host}:6379"),
        _ => format!("http://{user}:{password}@{host}:8080"),
    }
}

/// `node.charAt(0).toUpperCase() + node.slice(1)`
fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

impl ShowInternalCredentials {
    pub fn new(kind: ServiceKind, id: &str, cx: &mut Context<Self>) -> Self {
        let store = DatabaseStore::get(kind, id, cx);
        let sub = cx.observe(&store, |_, _, cx| cx.notify());
        Self {
            store,
            visible: HashSet::new(),
            _sub: sub,
        }
    }

    /// `<ToggleVisibilityInput disabled value>`
    fn secret(&self, key: &'static str, value: impl Into<SharedString>, cx: &mut Context<Self>) -> Div {
        toggle_visibility_input(
            key,
            value,
            self.visible.contains(key),
            cx.listener(move |this, _, _, cx| {
                if !this.visible.remove(key) {
                    this.visible.insert(key);
                }
                cx.notify();
            }),
        )
    }

    /// `<UpdateDatabasePassword onUpdatePassword>`: `changePassword` + toast + `invalidate`.
    fn on_update(&self, root: bool, cx: &mut Context<Self>) -> OnUpdate {
        let store = self.store.downgrade();
        let (kind, id) = {
            let s = self.store.read(cx);
            (s.kind, s.id.clone())
        };
        Rc::new(move |password: String, cx: &mut App| {
            let id = id.clone();
            let store = store.clone();
            let request = api::call(cx, move |c| async move {
                database::change_password(&c, kind, &id, &password, root).await
            });
            let async_cx = cx.to_async();
            Box::pin(async move {
                request.await?;
                async_cx.update(|cx| {
                    sonner::success(
                        if root { "Root password updated successfully" } else { "Password updated successfully" },
                        None,
                        cx,
                    );
                    database::reload_store(&store, cx);
                });
                Ok(())
            })
        })
    }

    fn password_row(&self, key: &'static str, value: String, update: Option<(&'static str, bool)>, cx: &mut Context<Self>) -> Div {
        let secret = self.secret(key, value, cx);
        div()
            .flex()
            .flex_row()
            .gap_2()
            .items_center()
            .child(secret)
            .when_some(update, |el, (label, root)| {
                let on_update = self.on_update(root, cx);
                el.child(update_database_password::trigger(
                    SharedString::from(format!("{key}-update")),
                    label,
                    on_update,
                ))
            })
    }
}

fn field(label: &'static str, control: impl IntoElement) -> Div {
    div().flex().flex_col().gap_2().child(form::label(label)).child(control)
}

impl Render for ShowInternalCredentials {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (kind, data) = {
            let s = self.store.read(cx);
            (s.kind, s.data.clone().unwrap_or_default())
        };
        let user = data.database_user.clone().unwrap_or_default();
        let password = data.database_password.clone().unwrap_or_default();
        let url = internal_url(kind, &data);

        let mut grid = div().grid().grid_cols(2).gap_8().w_full();
        match kind {
            ServiceKind::Libsql => {
                let node = data.sqld_node.clone().unwrap_or_default();
                let namespaces = data.enable_namespaces.unwrap_or(false).to_string();
                let replication = format!(
                    "http://{user}:{password}@{}:5001",
                    data.app_name
                );
                grid = grid
                    .child(field("User", form::copy_input("internal-user", user)))
                    .child(field("Sqld Node", disabled_select(capitalize(&node))))
                    .child(field("Password", div().flex().flex_row().gap_4().child(self.secret("password", password, cx))))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(field("Internal Port (Container)", form::disabled_input("8080", false)).w_full())
                            .child(field("Internal GRPC Port (Container)", form::disabled_input("5001", false)).w_full())
                            .child(field("Internal Admin Port (Container)", form::disabled_input("5000", false)).w_full()),
                    )
                    .child(field("Internal Host", form::copy_input("internal-host", data.app_name.clone())))
                    .child(field("Enable Namespaces", disabled_select(capitalize(&namespaces))))
                    .child(field("Internal Connection URL ", self.secret("url", url, cx)).col_span(2))
                    .child(field("Internal Replication Connection URL ", self.secret("replication-url", replication, cx)).col_span(2));
            }
            _ => {
                let has_db_name = !matches!(kind, ServiceKind::Mongo | ServiceKind::Redis);
                let has_root = matches!(kind, ServiceKind::Mysql | ServiceKind::Mariadb);
                let user = if kind == ServiceKind::Redis { "default".to_string() } else { user };
                let password_row = self.password_row("password", password, Some(("Password", false)), cx);
                grid = grid
                    .child(field("User", form::copy_input("internal-user", user)))
                    .when(has_db_name, |el| {
                        el.child(field(
                            "Database Name",
                            form::copy_input("internal-db", data.database_name.clone().unwrap_or_default()),
                        ))
                    })
                    .child(field("Password", password_row));
                if has_root {
                    let root = data.database_root_password.clone().unwrap_or_default();
                    let root_row = self.password_row("root-password", root, Some(("Root Password", true)), cx);
                    grid = grid.child(field("Root Password", root_row));
                }
                grid = grid
                    .child(field("Internal Port (Container)", form::disabled_input(internal_port(kind), false)))
                    .child(field("Internal Host", form::copy_input("internal-host", data.app_name.clone())))
                    .child(field("Internal Connection URL ", self.secret("url", url, cx)));
            }
        }

        div().flex().w_full().flex_col().gap_5().child(
            card::card()
                .bg(color::background())
                .child(card::card_header().child(div().text_xl().font_weight(FontWeight::MEDIUM).child("Internal Credentials")))
                .child(card::card_content().flex().w_full().flex_row().gap_4().child(grid)),
        )
    }
}
