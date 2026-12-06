//! ≈ `components/dashboard/settings/users/security-settings.tsx` (`SecuritySettings`):
//! "Require identity verification for sensitive actions" da organización (só owner).

use dokploy_api::routers::organization;
use gpui_kit::*;

use crate::components::dashboard::settings::shell;
use crate::components::dashboard::shared::form;
use crate::components::ui::icon::Lucide;
use crate::components::ui::{sonner, switch};
use crate::utils::{api, session};

pub struct SecuritySettings {
    pending: bool,
    _session: Subscription,
}

impl SecuritySettings {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let session = session::session(cx);
        Self {
            pending: false,
            _session: cx.observe(&session, |_, _, cx| cx.notify()),
        }
    }

    fn toggle(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.pending = true;
        cx.notify();
        let request = api::call(cx, move |c| async move {
            organization::update_sensitive_action_verification(&c, enabled).await
        });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        // `refetch()` de `organization.active`, que vive na sesión.
                        session::reload(cx);
                        sonner::success(
                            if enabled { "Identity verification enabled" } else { "Identity verification disabled" },
                            None,
                            cx,
                        );
                    }
                    Err(err) => {
                        sonner::error(shell::error_message(&err), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for SecuritySettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let organization = session::session(cx).read(cx).organization.clone();
        let checked = organization.as_ref().is_some_and(|o| o.require_sensitive_action_verification);
        let disabled = self.pending || organization.is_none();
        shell::settings_card(
            shell::max_w_5xl(),
            div()
                .flex()
                .flex_col()
                .child(shell::header(Lucide::ShieldCheck, "Security", "Security settings for this organization."))
                .child(
                    shell::content().py_6().child(
                        div()
                            .flex()
                            .items_start()
                            .justify_between()
                            .gap_6()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1()
                                    .child(form::label("Require identity verification for sensitive actions"))
                                    .child(form::description(
                                        "Members must confirm their identity (password, passkey or signing in again) before deleting resources or changing access. Verification lasts 5 minutes. API keys are not affected.",
                                    )),
                            )
                            .child(switch::switch(
                                "sensitive-action-verification",
                                checked,
                                disabled,
                                cx.listener(move |this, _, _, cx| this.toggle(!checked, cx)),
                            )),
                    ),
                ),
        )
    }
}
