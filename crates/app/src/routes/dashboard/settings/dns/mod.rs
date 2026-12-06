//! ≈ `apps/dokploy/src/routes/dashboard/settings/dns/`

pub mod dns_provider_id;
pub mod index;

use dokploy_api::routers::user;
use gpui_kit::*;

use crate::router::{self, Route};
use crate::utils::api;

/// O `beforeLoad` común ás tres rutas: `(user?.role ?? "member") === "member"` → `/`.
pub fn before_load<V: 'static>(window: &mut Window, cx: &mut Context<V>) -> Task<()> {
    let auth = api::call(cx, |c| async move { user::get(&c).await });
    cx.spawn_in(window, async move |this, cx| {
        let role = auth.await.map(|a| a.role).unwrap_or_else(|_| "member".into());
        if role == "member" {
            this.update_in(cx, |_, window, cx| router::navigate(Route::Home, window, cx)).ok();
        }
    })
}
