//! `/dashboard/settings/whitelabeling` · `apps/dokploy/src/routes/dashboard/settings/whitelabeling.tsx`
//!
//! `beforeLoad`: quen non sexa `owner` vai ao perfil.

use dokploy_api::routers::user;
use gpui_kit::*;

use crate::components::proprietary::enterprise_feature_gate::{self, LockedProps};
use crate::components::proprietary::whitelabeling::whitelabeling_settings::WhitelabelingSettings;
use crate::components::ui::card;
use crate::router::{self, Route, Settings};
use crate::utils::api;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| WhitelabelingPage::new(window, cx)).into()
}

struct WhitelabelingPage {
    have_valid_license: Option<bool>,
    settings: Option<Entity<WhitelabelingSettings>>,
    _before_load: Task<()>,
}

impl WhitelabelingPage {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let me = api::call(cx, |c| async move { user::get(&c).await });
        let before_load = cx.spawn_in(window, async move |this, cx| {
            // `user?.role !== "owner"` (tamén se falla a query).
            let is_owner = me.await.is_ok_and(|m| m.role == "owner");
            if !is_owner {
                this.update_in(cx, |_, window, cx| router::navigate(Route::Settings(Settings::Profile), window, cx))
                    .ok();
            }
        });
        enterprise_feature_gate::fetch_license(cx, |this: &mut Self, valid| this.have_valid_license = Some(valid));
        Self {
            have_valid_license: None,
            settings: None,
            _before_load: before_load,
        }
    }
}

impl Render for WhitelabelingPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.have_valid_license == Some(true) && self.settings.is_none() {
            self.settings = Some(cx.new(|cx| WhitelabelingSettings::new(window, cx)));
        }
        let settings = self.settings.clone();
        let gated = enterprise_feature_gate::gate(
            "whitelabeling-gate",
            self.have_valid_license,
            LockedProps {
                title: "Enterprise Whitelabeling",
                description: "Whitelabeling allows you to fully customize logos, colors, CSS, error pages, and more. Add a valid license to configure it.",
                cta_label: "Go to License",
            },
            window,
            || settings.map(|s| s.into_any_element()).unwrap_or_else(|| div().into_any_element()),
        );
        div().w_full().child(
            div().h_full().max_w(rems(64.)).mx_auto().flex().flex_col().gap_4().child(
                card::sidebar_card()
                    .h_full()
                    .mx_auto()
                    .child(card::inner().child(div().p_6().child(gated))),
            ),
        )
    }
}
