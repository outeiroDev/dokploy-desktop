//! `/dashboard/settings/sso` · `apps/dokploy/src/routes/dashboard/settings/sso.tsx`
//!
//! `beforeLoad`: os `member` van ao perfil. `loader`: `settings.isCloud` (en cloud non hai
//! "Self-hosted Restrictions"). Cada tarxeta vai detrás dun `EnterpriseFeatureGate`.

use dokploy_api::routers::{settings, user};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::settings::servers::actions::toggle_enforce_sso::ToggleEnforceSso;
use crate::components::dashboard::settings::servers::actions::toggle_remote_servers_only::ToggleRemoteServersOnly;
use crate::components::dashboard::settings::servers::ui::fetch;
use crate::components::proprietary::enterprise_feature_gate::{self, LockedProps};
use crate::components::proprietary::sso::forward_auth_servers::ForwardAuthServers;
use crate::components::proprietary::sso::sso_settings::SsoSettings;
use crate::components::ui::card;
use crate::router::{self, Route, Settings};
use crate::utils::api;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| SsoPage::new(window, cx)).into()
}

/// O contido con licenza (créase só cando o gate deixa pasar).
struct Licensed {
    sso: Entity<SsoSettings>,
    forward_auth: Entity<ForwardAuthServers>,
    remote_servers_only: Entity<ToggleRemoteServersOnly>,
    enforce_sso: Entity<ToggleEnforceSso>,
}

struct SsoPage {
    /// `Route.useLoaderData().isCloud` (mentres carga, como self-hosted).
    is_cloud: bool,
    have_valid_license: Option<bool>,
    licensed: Option<Licensed>,
    _before_load: Task<()>,
}

impl SsoPage {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let me = api::call(cx, |c| async move { user::get(&c).await });
        let before_load = cx.spawn_in(window, async move |this, cx| {
            // `(user?.role ?? "member") === "member"`
            let role = me.await.map(|m| m.role).unwrap_or_else(|_| "member".into());
            if role == "member" {
                this.update_in(cx, |_, window, cx| router::navigate(Route::Settings(Settings::Profile), window, cx))
                    .ok();
            }
        });
        fetch(cx, |c| async move { settings::is_cloud(&c).await }, |this: &mut Self, r, _| {
            this.is_cloud = r.unwrap_or(false);
        });
        enterprise_feature_gate::fetch_license(cx, |this: &mut Self, valid| this.have_valid_license = Some(valid));
        Self {
            is_cloud: false,
            have_valid_license: None,
            licensed: None,
            _before_load: before_load,
        }
    }
}

/// `<Card className="h-full bg-sidebar p-1.5 sm:p-2.5 rounded-xl mx-auto w-full">` + interior.
fn section(content: AnyElement) -> Div {
    card::sidebar_card().h_full().mx_auto().child(card::inner().child(content))
}

impl Render for SsoPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.have_valid_license == Some(true) && self.licensed.is_none() {
            self.licensed = Some(Licensed {
                sso: cx.new(SsoSettings::new),
                forward_auth: cx.new(|cx| ForwardAuthServers::new(window, cx)),
                remote_servers_only: cx.new(ToggleRemoteServersOnly::new),
                enforce_sso: cx.new(ToggleEnforceSso::new),
            });
        }
        let license = self.have_valid_license;
        let licensed = self.licensed.as_ref();
        let sso = enterprise_feature_gate::gate(
            "sso-gate",
            license,
            LockedProps {
                title: "Enterprise SSO",
                description: "Single sign-on (SSO) with OIDC and SAML is part of Dokploy Enterprise. Add a valid license to configure it.",
                cta_label: "Go to License",
            },
            window,
            || licensed.map(|l| l.sso.clone().into_any_element()).unwrap_or_else(|| div().into_any_element()),
        );
        let forward_auth = enterprise_feature_gate::gate(
            "forward-auth-gate",
            license,
            LockedProps {
                title: "Application Authentication",
                description: "Protect deployed applications behind an OIDC SSO gate (oauth2-proxy). Part of Dokploy Enterprise.",
                cta_label: "Go to License",
            },
            window,
            || licensed.map(|l| l.forward_auth.clone().into_any_element()).unwrap_or_else(|| div().into_any_element()),
        );
        let restrictions = (!self.is_cloud).then(|| {
            enterprise_feature_gate::gate(
                "restrictions-gate",
                license,
                LockedProps {
                    title: "Self-hosted Restrictions",
                    description: "Deployment and authentication restrictions are part of Dokploy Enterprise. Add a valid license to configure them.",
                    cta_label: "Go to License",
                },
                window,
                || {
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            card::card_header()
                                .child(card::title_xl("Self-hosted Restrictions"))
                                .child(card::description("Control deployment targets and authentication behavior.")),
                        )
                        .child(
                            card::card_content()
                                .flex()
                                .flex_col()
                                .gap_4()
                                .when_some(licensed, |el, l| {
                                    el.child(l.remote_servers_only.clone()).child(l.enforce_sso.clone())
                                }),
                        )
                        .into_any_element()
                },
            )
        });

        div().w_full().child(
            div()
                .h_full()
                .max_w(rems(64.))
                .mx_auto()
                .flex()
                .flex_col()
                .gap_4()
                .child(section(sso))
                .child(section(forward_auth))
                .when_some(restrictions, |el, r| el.child(section(r))),
        )
    }
}
