//! `/dashboard/settings/billing` · `apps/dokploy/src/routes/dashboard/settings/billing.tsx`
//!
//! `beforeLoad` (igual en `invoices` e `cloud-servers`): fóra de Dokploy Cloud vai a
//! `/dashboard/home` e se o usuario non é `owner` vai a `/`. Mentres se comproba non
//! se pinta nada, coma o `beforeLoad` de TanStack.

use dokploy_api::routers::{settings, user};
use gpui_kit::*;

use crate::components::dashboard::settings::billing::show_billing::ShowBilling;
use crate::router::{self, Route};
use crate::utils::api;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    guard(window, cx, |window, cx| cx.new(|cx| ShowBilling::new(window, cx)).into())
}

/// `beforeLoad` común: `build` monta a páxina cando se confirma cloud + owner.
pub fn guard(
    window: &mut Window,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> AnyView + 'static,
) -> AnyView {
    cx.new(|cx| CloudOwnerGuard::new(build, window, cx)).into()
}

struct CloudOwnerGuard {
    content: Option<AnyView>,
    _before_load: Task<()>,
}

impl CloudOwnerGuard {
    fn new(
        build: impl FnOnce(&mut Window, &mut App) -> AnyView + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let is_cloud = api::call(cx, |c| async move { settings::is_cloud(&c).await });
        let me = api::call(cx, |c| async move { user::get(&c).await });
        let before_load = cx.spawn_in(window, async move |this, cx| {
            let is_cloud = is_cloud.await.unwrap_or(false);
            let is_owner = is_cloud && me.await.is_ok_and(|m| m.role == "owner");
            this.update_in(cx, |this, window, cx| {
                if !is_cloud || !is_owner {
                    // `redirect({ to: "/dashboard/home" })` e `redirect({ to: "/" })`: as dúas acaban en Home.
                    router::navigate(Route::Home, window, cx);
                    return;
                }
                this.content = Some(build(window, cx));
                cx.notify();
            })
            .ok();
        });
        Self { content: None, _before_load: before_load }
    }
}

impl Render for CloudOwnerGuard {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w_full().children(self.content.clone())
    }
}
