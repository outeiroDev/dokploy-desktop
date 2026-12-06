//! `/dashboard/settings/secrets` · `apps/dokploy/src/routes/dashboard/settings/secrets.tsx`
//!
//! `beforeLoad`: os membros (`(user?.role ?? "member") === "member"`) volven a Home.
//! A páxina só pinta `ShowVaultProviders` (`flex flex-col gap-4 w-full`).

use dokploy_api::routers::user;
use gpui_kit::*;

use crate::components::dashboard::settings::vault::show_vault_providers::ShowVaultProviders;
use crate::router::{self, Route};
use crate::utils::api;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| SecretsPage::new(window, cx)).into()
}

struct SecretsPage {
    providers: Entity<ShowVaultProviders>,
    _before_load: Task<()>,
}

impl SecretsPage {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let auth = api::call(cx, |c| async move { user::get(&c).await });
        let before_load = cx.spawn_in(window, async move |this, cx| {
            // `user.get.fetch().catch(() => null)`: sen usuario cóntase como membro.
            let role = auth.await.map(|a| a.role).unwrap_or_else(|_| "member".into());
            if role == "member" {
                this.update_in(cx, |_, window, cx| router::navigate(Route::Home, window, cx)).ok();
            }
        });
        Self {
            providers: cx.new(ShowVaultProviders::new),
            _before_load: before_load,
        }
    }
}

impl Render for SecretsPage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().gap_4().w_full().child(self.providers.clone())
    }
}
