//! ≈ o selector "Select a Server" que repiten add-application/compose/database/import/template
//! (`server.withSSHKey`, `settings.isCloud`, `settings.getWebServerSettings`).

use dokploy_api::routers::{server, settings};
use dokploy_api::schema::ServerOption;
use gpui_kit::*;

use crate::components::dashboard::shared::form_select::{FormSelect, SelectOption};
use crate::utils::{api, session};

/// Valor do servidor local en todos os selectores de servidor.
pub const DOKPLOY: &str = "dokploy";

/// "Select a Server" dos diálogos de crear servizos (`server.withSSHKey`,
/// `settings.isCloud`, `settings.getWebServerSettings`).
/// O estado (lista e `showLocalOption = !isCloud && !remoteServersOnly`) vai á vista
/// vía `HasServerChoice`.
pub struct ServerChoice;

impl ServerChoice {
    /// `with_ip`: amosar a IP á dereita (add-application/compose/import).
    pub fn load<T: HasServerChoice + 'static>(with_ip: bool, window: &mut Window, cx: &mut Context<T>) -> Entity<FormSelect> {
        let select = cx.new(|_| FormSelect::new("Dokploy"));
        let request = api::call(cx, |c| async move {
            let servers = server::with_ssh_key_options(&c).await.unwrap_or_default();
            let remote_only = settings::get_web_server_settings(&c)
                .await
                .ok()
                .flatten()
                .is_some_and(|s| s.remote_servers_only);
            Ok((servers, remote_only))
        });
        let target = select.clone();
        cx.spawn_in(window, async move |this, cx| {
            let Ok((servers, remote_only)) = request.await else { return };
            this.update(cx, |this, cx| {
                let is_cloud = session::session(cx).read(cx).is_cloud;
                let show_local = !is_cloud && !remote_only;
                let mut options = Vec::new();
                if show_local {
                    options.push(SelectOption::new(DOKPLOY, "Dokploy").hint("Default"));
                }
                options.extend(servers.iter().map(|s| {
                    let o = SelectOption::new(s.server_id.clone(), s.name.clone());
                    if with_ip { o.hint(s.ip_address.clone()) } else { o }
                }));
                let total = options.len();
                target.update(cx, |s, cx| {
                    s.set_options(options, cx);
                    s.set_footer(Some(format!("Servers ({total})").into()), cx);
                    s.set_placeholder(if show_local { "Dokploy" } else { "Select a Server" }, cx);
                    if show_local {
                        s.set_value(DOKPLOY, cx);
                    }
                });
                this.set_servers(servers, show_local, cx);
            })
            .ok();
        })
        .detach();
        select
    }
}

/// As vistas co selector de servidor gardan a lista e se se mostra o local.
pub trait HasServerChoice {
    fn set_servers(&mut self, servers: Vec<ServerOption>, show_local: bool, cx: &mut Context<Self>)
    where
        Self: Sized;
}

/// `serverId === "dokploy" ? undefined : serverId` (baleiro = sen elixir).
pub fn server_id(select: &Entity<FormSelect>, cx: &App) -> Option<String> {
    let value = select.read(cx).value();
    (!value.is_empty() && value != DOKPLOY).then(|| value.to_string())
}
