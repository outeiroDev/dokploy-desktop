//! `/dashboard/settings/license` · `apps/dokploy/src/routes/dashboard/settings/license.tsx`
//!
//! `beforeLoad`: quen non é owner (`user?.role !== "owner"`, tamén se falla `user.get`)
//! vai a Profile. A páxina envolve `LicenseKeySettings` nunha tarxeta `max-w-5xl`.

use dokploy_api::routers::user;
use gpui_kit::*;

use crate::components::proprietary::license_keys::license_key::LicenseKeySettings;
use crate::components::ui::card;
use crate::globals::{color, radius};
use crate::router::{self, Route, Settings};
use crate::utils::api;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| LicensePage::new(window, cx)).into()
}

struct LicensePage {
    settings: Entity<LicenseKeySettings>,
    _before_load: Task<()>,
}

impl LicensePage {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let auth = api::call(cx, |c| async move { user::get(&c).await });
        let before_load = cx.spawn_in(window, async move |this, cx| {
            let is_owner = auth.await.is_ok_and(|a| a.role == "owner");
            if !is_owner {
                this.update_in(cx, |_, window, cx| {
                    router::navigate(Route::Settings(Settings::Profile), window, cx)
                })
                .ok();
            }
        });
        Self {
            settings: cx.new(|cx| LicenseKeySettings::new(window, cx)),
            _before_load: before_load,
        }
    }
}

impl Render for LicensePage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w_full().child(
            div()
                .flex()
                .flex_col()
                .gap_4()
                .h_full()
                .w_full()
                .max_w(px(1024.))
                .mx_auto()
                .rounded(radius::xl())
                .child(
                    card::card().h_full().bg(color::sidebar()).p_2p5().w_full().mx_auto().child(
                        card::inner().child(div().p_6().child(self.settings.clone())),
                    ),
                ),
        )
    }
}
