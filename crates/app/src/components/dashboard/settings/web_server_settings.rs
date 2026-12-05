//! `api.settings.getWebServerSettings.useQuery()` compartida: en Dokploy React Query
//! reparte a mesma caché entre `WebDomain`, `WebServer`, `UpdateServerIp` e
//! `ToggleDockerCleanup`, e o `refetch()` dun actualiza os demais.

use dokploy_api::routers::settings;
use dokploy_api::schema::WebServerSettings;
use gpui_kit::*;

use crate::utils::api;

#[derive(Default)]
pub struct WebServerSettingsQuery {
    /// `None` mentres carga (ou en cloud, onde Dokploy devolve `null`).
    pub data: Option<WebServerSettings>,
}

struct Global(Entity<WebServerSettingsQuery>);

impl gpui_kit::Global for Global {}

/// A caché (créase e cárgase a primeira vez).
pub fn get(cx: &mut App) -> Entity<WebServerSettingsQuery> {
    if let Some(g) = cx.try_global::<Global>() {
        return g.0.clone();
    }
    let query = cx.new(|_| WebServerSettingsQuery::default());
    cx.set_global(Global(query.clone()));
    refetch(cx);
    query
}

/// `refetch()`
pub fn refetch(cx: &mut App) {
    let query = get(cx);
    let request = api::call(cx, |c| async move { settings::get_web_server_settings(&c).await });
    cx.spawn(async move |cx| match request.await {
        Ok(data) => {
            query.update(cx, |q, cx| {
                q.data = data;
                cx.notify();
            });
        }
        Err(err) => eprintln!("dokploy-desk: {err:#}"),
    })
    .detach();
}
