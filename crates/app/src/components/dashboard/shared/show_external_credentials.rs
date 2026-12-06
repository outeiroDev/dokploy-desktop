//! ≈ `components/dashboard/<db>/general/show-external-<db>-credentials.tsx`: porto externo
//! (en libsql tamén os de GRPC e admin) e a URL de conexión dende internet.

use std::collections::HashSet;

use dokploy_api::routers::libsql;
use dokploy_api::schema::{Database, ServiceKind};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::database::{self, DatabaseStore};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::toggle_visibility_input::toggle_visibility_input;
use crate::components::ui::button::Button;
use crate::components::ui::{card, form, sonner};
use crate::globals::color;
use crate::router::{self, Route, Settings};
use crate::utils::api;

/// `placeholder` do porto externo.
fn port_placeholder(kind: ServiceKind) -> &'static str {
    match kind {
        ServiceKind::Postgres => "5432",
        ServiceKind::Mysql | ServiceKind::Mariadb => "3306",
        ServiceKind::Mongo => "27017",
        ServiceKind::Redis => "6379",
        _ => "8080",
    }
}

/// `buildConnectionUrl()` (o porto vén do formulario ou do gardado).
pub fn external_url(kind: ServiceKind, d: &Database, ip: &str, port: &str) -> String {
    let user = d.database_user.as_deref().unwrap_or_default();
    let password = d.database_password.as_deref().unwrap_or_default();
    let db = d.database_name.as_deref().unwrap_or_default();
    match kind {
        ServiceKind::Postgres => format!("postgresql://{user}:{password}@{ip}:{port}/{db}"),
        ServiceKind::Mysql => format!("mysql://{user}:{password}@{ip}:{port}/{db}"),
        ServiceKind::Mariadb => format!("mariadb://{user}:{password}@{ip}:{port}/{db}"),
        ServiceKind::Mongo => format!(
            "mongodb://{user}:{password}@{ip}:{port}/?authSource=admin{}",
            if d.replica_sets.unwrap_or(false) { "" } else { "&directConnection=true" }
        ),
        ServiceKind::Redis => format!("redis://default:{password}@{ip}:{port}"),
        _ => format!("http://{user}:{password}@{ip}:{port}"),
    }
}

pub struct ShowExternalCredentials {
    store: Entity<DatabaseStore>,
    port: Entity<InputState>,
    /// libsql
    grpc_port: Entity<InputState>,
    /// libsql
    admin_port: Entity<InputState>,
    errors: [Option<&'static str>; 3],
    visible: HashSet<&'static str>,
    pending: bool,
    /// O formulario xa se encheu cos datos (`form.reset` do `useEffect`).
    filled: bool,
    _subs: Vec<Subscription>,
}

impl ShowExternalCredentials {
    pub fn new(kind: ServiceKind, id: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = DatabaseStore::get(kind, id, cx);
        let port = cx.new(|cx| InputState::new(window, cx).placeholder(port_placeholder(kind)));
        let grpc_port = cx.new(|cx| InputState::new(window, cx).placeholder("5001"));
        let admin_port = cx.new(|cx| InputState::new(window, cx).placeholder("5000"));
        let subs = vec![
            cx.observe_in(&store, window, |this, _, window, cx| {
                this.fill(window, cx);
                cx.notify();
            }),
            // `form.watch("externalPort")` recalcula a URL.
            cx.subscribe(&port, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.subscribe(&grpc_port, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        let mut this = Self {
            store,
            port,
            grpc_port,
            admin_port,
            errors: [None; 3],
            visible: HashSet::new(),
            pending: false,
            filled: false,
            _subs: subs,
        };
        this.fill(window, cx);
        this
    }

    /// `form.reset({ externalPort })` cando chegan os datos (só se hai porto, coma en Dokploy).
    fn fill(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = self.store.read(cx).data.clone() else {
            return;
        };
        if self.filled {
            return;
        }
        self.filled = true;
        let set = |state: &Entity<InputState>, value: Option<u16>, window: &mut Window, cx: &mut Context<Self>| {
            if let Some(v) = value {
                state.update(cx, |s, cx| s.set_value(v.to_string(), window, cx));
            }
        };
        set(&self.port, d.external_port, window, cx);
        set(&self.grpc_port, d.external_grpc_port, window, cx);
        set(&self.admin_port, d.external_admin_port, window, cx);
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let parsed = [&self.port, &self.grpc_port, &self.admin_port].map(|s| parse_port(&form::value(s, cx)));
        self.errors = parsed.map(|p| p.err());
        if self.errors.iter().any(Option::is_some) {
            cx.notify();
            return;
        }
        let [port, grpc, admin] = parsed.map(|p| p.ok().flatten());
        let (kind, id) = {
            let s = self.store.read(cx);
            (s.kind, s.id.clone())
        };
        self.pending = true;
        cx.notify();
        let request = api::call(cx, move |c| async move {
            match kind {
                ServiceKind::Libsql => libsql::save_external_ports(&c, &id, port, grpc, admin).await,
                _ => database::save_external_port(&c, kind, &id, port).await,
            }
        });
        let libsql = kind == ServiceKind::Libsql;
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success(
                            if libsql { "External port/ports updated" } else { "External Port updated" },
                            None,
                            cx,
                        );
                        this.store.update(cx, |s, cx| s.reload(cx));
                    }
                    Err(err) => {
                        let message = api_message(&err);
                        let fallback = if libsql {
                            "Error saving the external port/ports"
                        } else {
                            "Error saving the external port"
                        };
                        sonner::error(message.unwrap_or_else(|| fallback.to_string()), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn secret(&self, key: &'static str, value: String, cx: &mut Context<Self>) -> Div {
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

    fn port_field(&self, label: &'static str, state: &Entity<InputState>, error: Option<&'static str>) -> Div {
        form::field(form::label(label), form::input(state), None, error.map(Into::into))
    }
}

/// `error.message` dun erro de tRPC (`{"message": ...}` no corpo da resposta).
pub fn api_message(err: &anyhow::Error) -> Option<String> {
    if let Some(dokploy_api::Error::Api { body, .. }) = err.downcast_ref::<dokploy_api::Error>() {
        return serde_json::from_str::<serde_json::Value>(body)
            .ok()
            .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(str::to_string));
    }
    None
}

impl Render for ShowExternalCredentials {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (kind, data, ip) = {
            let s = self.store.read(cx);
            (s.kind, s.data.clone().unwrap_or_default(), s.ip())
        };
        let remote = data.server_id.is_some();
        let watched = |state: &Entity<InputState>, saved: Option<u16>, cx: &App| {
            let v = form::value(state, cx);
            if v.is_empty() { saved.map(|p| p.to_string()).unwrap_or_default() } else { v }
        };
        let url = external_url(kind, &data, &ip, &watched(&self.port, data.external_port, cx));
        let grpc_url = external_url(kind, &data, &ip, &watched(&self.grpc_port, data.external_grpc_port, cx));
        let libsql = kind == ServiceKind::Libsql;
        let replica = data.sqld_node.as_deref() == Some("replica");

        let host = |label: &'static str, secret: Div| {
            div().grid().w_full().gap_8().child(div().flex().flex_col().gap_3().child(form::label(label)).child(secret))
        };

        let form_el = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.port_field("External Port (Internet)", &self.port, self.errors[0]))
            .when(data.external_port.is_some(), |el| el.child(host("External Host", self.secret("url", url, cx))))
            .when(libsql, |el| {
                el.child(self.port_field("External Admin Port (Internet)", &self.admin_port, self.errors[2]))
                    .when(!replica, |el| {
                        el.child(self.port_field("External GRPC Port (Internet)", &self.grpc_port, self.errors[1]))
                            .when(data.external_grpc_port.is_some(), |el| {
                                el.child(host("External GRPC Host", self.secret("grpc-url", grpc_url, cx)))
                            })
                    })
            })
            .child(
                div().flex().justify_end().child(
                    Button::new("save-external-port")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, _, cx| this.submit(cx)))
                        .child("Save"),
                ),
            );

        let warning = ip.is_empty().then(|| {
            let link = if remote {
                "Remote Servers -> Server -> Edit Server -> Update IP Address"
            } else {
                "Web Server -> Server -> Update Server IP"
            };
            alert_block(
                AlertType::Warning,
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .child("You need to set an IP address in your")
                    .child(
                        div()
                            .id("server-ip-link")
                            .text_color(color::primary())
                            .cursor_pointer()
                            .on_click(|_, window, cx| router::navigate(Route::Settings(Settings::Server), window, cx))
                            .child(link),
                    )
                    .child("to fix the database url connection."),
            )
        });

        div().flex().w_full().flex_col().gap_5().child(
            card::card()
                .bg(color::background())
                .child(
                    card::card_header()
                        .child(div().text_xl().font_weight(FontWeight::MEDIUM).child("External Credentials"))
                        .child(card::description(
                            "In order to make the database reachable through the internet, you must set a port and ensure that the port is not being used by another application or database",
                        )),
                )
                .child(card::card_content().flex().w_full().flex_col().gap_4().children(warning).child(form_el)),
        )
    }
}

/// `z.preprocess(parseInt).number().gte(0).lte(65535).nullable()` dos portos externos:
/// baleiro ou non numérico → `None`; fóra de rango → erro.
pub fn parse_port(raw: &str) -> Result<Option<u16>, &'static str> {
    let digits: String = raw.trim().chars().take_while(|c| c.is_ascii_digit() || *c == '-').collect();
    match digits.parse::<i64>() {
        Err(_) => Ok(None),
        Ok(n) if (0..=65535).contains(&n) => Ok(Some(n as u16)),
        Ok(_) => Err("Range must be 0 - 65535"),
    }
}

#[cfg(test)]
mod tests {
    use super::parse_port;

    #[test]
    fn ports_like_zod() {
        assert_eq!(parse_port(""), Ok(None));
        assert_eq!(parse_port("abc"), Ok(None));
        assert_eq!(parse_port("5432"), Ok(Some(5432)));
        assert_eq!(parse_port("5432abc"), Ok(Some(5432)));
        assert_eq!(parse_port("70000"), Err("Range must be 0 - 65535"));
        assert_eq!(parse_port("-1"), Err("Range must be 0 - 65535"));
    }
}
