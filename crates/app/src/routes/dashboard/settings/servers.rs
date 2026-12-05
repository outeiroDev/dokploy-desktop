//! `/dashboard/settings/servers` · `apps/dokploy/src/routes/dashboard/settings/servers.tsx`
//!
//! `beforeLoad`: os membros (`role === "member"`) van a Profile. A páxina só pinta
//! `ShowServers` (`flex flex-col gap-4 w-full`); o layout de settings vai por fóra.

use dokploy_api::routers::user;
use gpui_kit::*;

use crate::components::dashboard::settings::servers::show_servers::ShowServers;
use crate::router::{self, Route, Settings};
use crate::utils::api;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| ServersPage::new(window, cx)).into()
}

struct ServersPage {
    servers: Entity<ShowServers>,
    _before_load: Task<()>,
}

impl ServersPage {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let auth = api::call(cx, |c| async move { user::get(&c).await });
        let before_load = cx.spawn_in(window, async move |this, cx| {
            let role = auth.await.map(|a| a.role).unwrap_or_else(|_| "member".into());
            if role == "member" {
                this.update_in(cx, |_, window, cx| {
                    router::navigate(Route::Settings(Settings::Profile), window, cx)
                })
                .ok();
            }
        });
        Self {
            servers: cx.new(ShowServers::new),
            _before_load: before_load,
        }
    }
}

impl Render for ServersPage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().gap_4().w_full().child(self.servers.clone())
    }
}
