//! Base común das seis bases de datos de Dokploy (postgres, mysql, mariadb, mongo, redis,
//! libsql). En Dokploy cada motor ten a súa copia dos compoñentes (`show-general-<db>.tsx`,
//! `update-<db>.tsx`...) que só cambian nos textos e no router tRPC: aquí os textos viven en
//! `components/dashboard/<db>/mod.rs` (`SPEC`) e as chamadas despáchanse polo `ServiceKind`.
//!
//! `DatabaseStore` fai o papel da caché de react-query de `api.<db>.one`: unha entidade por
//! servizo que comparten a cabeceira e todas as pestanas, e que se recarga tras cada mutation.

use std::collections::HashMap;

use dokploy_api::routers::{libsql, mariadb, mongo, mysql, postgres, redis, settings};
use dokploy_api::schema::{Database, ServiceKind};
use dokploy_api::{Client, Result};
use futures::channel::mpsc::UnboundedSender;
use gpui_kit::*;
use serde_json::{Map, Value};

use crate::components::dashboard::{
    libsql as libsql_ui, mariadb as mariadb_ui, mongo as mongo_ui, mysql as mysql_ui, postgres as postgres_ui,
    redis as redis_ui,
};
use crate::utils::api;

/// Textos que cambian dun motor a outro nos compoñentes duplicados de Dokploy.
pub struct DatabaseSpec {
    /// `show-general-<db>.tsx`: nome nos títulos e toasts ("PostgreSQL", "Mariadb"...).
    pub title: &'static str,
    /// Nome en "Are you sure you want to deploy/start/stop this <x>?".
    pub confirm_name: &'static str,
    /// Nome en "Are you sure you want to reload this <x>?".
    pub reload_name: &'static str,
    /// Nome nos tooltips ("Downloads and sets up the <x> database").
    pub tooltip_name: &'static str,
    /// `update-<db>.tsx`: `DialogTitle`, `DialogDescription` e os toasts.
    pub update_title: &'static str,
    pub update_description: &'static str,
    pub update_success: &'static str,
    pub update_error: &'static str,
}

pub fn spec(kind: ServiceKind) -> &'static DatabaseSpec {
    match kind {
        ServiceKind::Postgres => &postgres_ui::SPEC,
        ServiceKind::Mysql => &mysql_ui::SPEC,
        ServiceKind::Mariadb => &mariadb_ui::SPEC,
        ServiceKind::Mongo => &mongo_ui::SPEC,
        ServiceKind::Redis => &redis_ui::SPEC,
        ServiceKind::Libsql => &libsql_ui::SPEC,
        ServiceKind::Application | ServiceKind::Compose => unreachable!("non é unha base de datos"),
    }
}

/// Executa `$body` co módulo do router (`postgres`, `mysql`...) do `kind` como `$m`.
macro_rules! per_kind {
    ($kind:expr, $m:ident => $body:expr) => {
        match $kind {
            ServiceKind::Postgres => {
                use postgres as $m;
                $body
            }
            ServiceKind::Mysql => {
                use mysql as $m;
                $body
            }
            ServiceKind::Mariadb => {
                use mariadb as $m;
                $body
            }
            ServiceKind::Mongo => {
                use mongo as $m;
                $body
            }
            ServiceKind::Redis => {
                use redis as $m;
                $body
            }
            ServiceKind::Libsql => {
                use libsql as $m;
                $body
            }
            ServiceKind::Application | ServiceKind::Compose => {
                Err(dokploy_api::Error::Ws("non é unha base de datos".into()))
            }
        }
    };
}

// --- Chamadas ao router de cada motor ---

pub async fn start(c: &Client, kind: ServiceKind, id: &str) -> Result<()> {
    per_kind!(kind, m => m::start(c, id).await)
}

pub async fn stop(c: &Client, kind: ServiceKind, id: &str) -> Result<()> {
    per_kind!(kind, m => m::stop(c, id).await)
}

pub async fn reload(c: &Client, kind: ServiceKind, id: &str, app_name: &str) -> Result<()> {
    per_kind!(kind, m => m::reload(c, id, app_name).await)
}

pub async fn rebuild(c: &Client, kind: ServiceKind, id: &str) -> Result<()> {
    per_kind!(kind, m => m::rebuild(c, id).await)
}

pub async fn update(c: &Client, kind: ServiceKind, id: &str, fields: Map<String, Value>) -> Result<()> {
    per_kind!(kind, m => m::update(c, id, fields).await)
}

pub async fn deploy_with_logs(c: &Client, kind: ServiceKind, id: &str, tx: UnboundedSender<String>) -> Result<()> {
    per_kind!(kind, m => m::deploy_with_logs(c, id, tx).await)
}

/// `saveExternalPort` (en libsql `saveExternalPorts` co porto HTTP só).
pub async fn save_external_port(c: &Client, kind: ServiceKind, id: &str, port: Option<u16>) -> Result<()> {
    match kind {
        ServiceKind::Postgres => postgres::save_external_port(c, id, port).await,
        ServiceKind::Mysql => mysql::save_external_port(c, id, port).await,
        ServiceKind::Mariadb => mariadb::save_external_port(c, id, port).await,
        ServiceKind::Mongo => mongo::save_external_port(c, id, port).await,
        ServiceKind::Redis => redis::save_external_port(c, id, port).await,
        ServiceKind::Libsql => libsql::save_external_ports(c, id, port, None, None).await,
        _ => Err(dokploy_api::Error::Ws("non é unha base de datos".into())),
    }
}

/// `changePassword`. `root`: o contrasinal de root de mysql/mariadb (`type: "root"`).
pub async fn change_password(c: &Client, kind: ServiceKind, id: &str, password: &str, root: bool) -> Result<()> {
    let kind_type = if root { "root" } else { "user" };
    match kind {
        ServiceKind::Postgres => postgres::change_password(c, id, password).await,
        ServiceKind::Mongo => mongo::change_password(c, id, password).await,
        ServiceKind::Redis => redis::change_password(c, id, password).await,
        ServiceKind::Mysql => mysql::change_password(c, id, password, kind_type).await,
        ServiceKind::Mariadb => mariadb::change_password(c, id, password, kind_type).await,
        _ => Err(dokploy_api::Error::Ws("changePassword non existe para este tipo".into())),
    }
}

// --- Caché compartida de `<db>.one` ---

pub struct DatabaseStore {
    pub kind: ServiceKind,
    pub id: String,
    /// `api.<db>.one` (`None` mentres carga).
    pub data: Option<Database>,
    /// A mesma resposta en JSON (a pestana Advanced le os campos por nome).
    pub raw: Option<Value>,
    /// `api.settings.getIp`
    pub server_ip: String,
    /// O primeiro `one` fallou (Dokploy redirixe a `/dashboard/home`).
    pub failed: bool,
}

#[derive(Default)]
struct Stores(HashMap<(ServiceKind, String), WeakEntity<DatabaseStore>>);

impl Global for Stores {}

impl DatabaseStore {
    /// A entidade do servizo `id` (créase e cárgase a primeira vez).
    pub fn get(kind: ServiceKind, id: &str, cx: &mut App) -> Entity<Self> {
        let key = (kind, id.to_string());
        if let Some(store) = cx.default_global::<Stores>().0.get(&key).and_then(WeakEntity::upgrade) {
            return store;
        }
        let store = cx.new(|cx| {
            let mut store = Self {
                kind,
                id: id.to_string(),
                data: None,
                raw: None,
                server_ip: String::new(),
                failed: false,
            };
            store.reload(cx);
            let ip = api::call(cx, |c| async move { settings::get_ip(&c).await });
            cx.spawn(async move |this, cx| {
                if let Ok(ip) = ip.await {
                    this.update(cx, |this, cx| {
                        this.server_ip = ip;
                        cx.notify();
                    })
                    .ok();
                }
            })
            .detach();
            store
        });
        cx.default_global::<Stores>().0.insert(key, store.downgrade());
        store
    }

    /// `utils.<db>.one.invalidate()` / `refetch()`.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let (kind, id) = (self.kind, self.id.clone());
        let request = api::call(cx, move |c| async move { dokploy_api::routers::one_value(&c, kind, &id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                match result.and_then(|raw| Ok((serde_json::from_value::<Database>(raw.clone())?, raw))) {
                    Ok((data, raw)) => {
                        this.data = Some(data);
                        this.raw = Some(raw);
                    }
                    Err(err) => {
                        eprintln!("dokploy-desk: {err:#}");
                        if this.data.is_none() {
                            this.failed = true;
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `data?.server?.ipAddress || serverIp`
    pub fn ip(&self) -> String {
        self.data
            .as_ref()
            .and_then(|d| d.server.as_ref())
            .map(|s| s.ip_address.clone())
            .filter(|ip| !ip.is_empty())
            .unwrap_or_else(|| self.server_ip.clone())
    }
}

/// Recarga o servizo dende calquera callback (`refetch()` tras unha mutation).
pub fn reload_store(store: &WeakEntity<DatabaseStore>, cx: &mut App) {
    store.update(cx, |s, cx| s.reload(cx)).ok();
}
