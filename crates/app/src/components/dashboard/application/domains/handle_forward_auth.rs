//! ≈ `domains/handle-forward-auth.tsx`: protexer un dominio cunha aplicación con SSO
//! (forward auth) e as listas de acceso da aplicación. Só con licenza enterprise válida.

use dokploy_api::routers::proprietary::forward_auth;
use dokploy_api::routers::{self as api_routers};
use dokploy_api::schema::ServiceKind;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::*;

use super::compose_services::api_message;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::components::ui::switch::switch;
use crate::globals::{color, radius};
use crate::utils::{Callback, api};

/// O disparador (`ShieldCheck`, verde se o dominio xa está protexido).
pub fn forward_auth_button(
    id: impl Into<ElementId>,
    domain_id: String,
    application_id: String,
    enabled: bool,
    on_changed: Callback,
) -> Button {
    Button::new(id)
        .variant(Variant::Ghost)
        .size(Size::Icon)
        .on_click(move |_, window, cx| {
            open(domain_id.clone(), application_id.clone(), on_changed.clone(), window, cx)
        })
        .child(icon(Lucide::ShieldCheck).text_color(if enabled { color::emerald_500() } else { color::primary() }))
}

pub fn open(domain_id: String, application_id: String, on_changed: Callback, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| HandleForwardAuth::new(domain_id, application_id, on_changed, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(512.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("SSO Authentication"))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child("Require visitors to authenticate against your identity provider before reaching this application."),
                    ),
            )
            .child(view.clone())
    });
}

pub struct HandleForwardAuth {
    domain_id: String,
    application_id: String,
    /// `forwardAuth.status`
    enabled: bool,
    pending: bool,
    /// `SsoAllowlistForm`: `None` ata que chega `application.one`.
    allowlist: Option<[Entity<TextareaState>; 3]>,
    saving: bool,
    on_changed: Callback,
}

/// `toText`
fn to_text(values: Option<Vec<String>>) -> String {
    values.unwrap_or_default().join("\n")
}

/// `toList`: separa por saltos de liña ou comas.
pub fn to_list(text: &str) -> Vec<String> {
    text.split(['\n', ','])
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
        .collect()
}

impl HandleForwardAuth {
    fn new(
        domain_id: String,
        application_id: String,
        on_changed: Callback,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let id = domain_id.clone();
        let status = api::call(cx, move |c| async move { forward_auth::status(&c, &id).await });
        cx.spawn(async move |this, cx| {
            if let Ok(s) = status.await {
                this.update(cx, |this, cx| {
                    this.enabled = s.enabled;
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
        let mut this = Self {
            domain_id,
            application_id,
            enabled: false,
            pending: false,
            allowlist: None,
            saving: false,
            on_changed,
        };
        this.load_application(window, cx);
        this
    }

    /// `api.application.one`: as listas actuais enchen o formulario.
    fn load_application(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.application_id.clone();
        let request = api::call(cx, move |c| async move { api_routers::one(&c, ServiceKind::Application, &id).await });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(app) = request.await else { return };
            this.update_in(cx, |this, window, cx| {
                let area = |placeholder: &'static str, value: String, window: &mut Window, cx: &mut Context<Self>| {
                    cx.new(|cx| {
                        let mut state = TextareaState::new(window, cx).placeholder(placeholder).rows(3);
                        state.set_value(value, window, cx);
                        state
                    })
                };
                this.allowlist = Some([
                    area("jane@acme.com\njohn@acme.com", to_text(app.sso_allowed_emails), window, cx),
                    area("engineering\ndevops", to_text(app.sso_allowed_groups), window, cx),
                    area("acme.com", to_text(app.sso_allowed_email_domains), window, cx),
                ]);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn toggle(&mut self, next: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.pending = true;
        cx.notify();
        let id = self.domain_id.clone();
        let request = api::call(cx, move |c| async move {
            if next {
                forward_auth::enable(&c, &id).await
            } else {
                forward_auth::disable(&c, &id).await
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        this.enabled = next;
                        sonner::success(
                            if next {
                                "SSO authentication enabled for this domain"
                            } else {
                                "SSO authentication disabled for this domain"
                            },
                            None,
                            cx,
                        );
                        (this.on_changed)(window, cx);
                    }
                    Err(err) => {
                        sonner::error(api_message(&err), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(areas) = &self.allowlist else { return };
        let [emails, groups, domains] = areas.clone().map(|a| to_list(&a.read(cx).value()));
        self.saving = true;
        cx.notify();
        let id = self.application_id.clone();
        let request = api::call(cx, move |c| async move {
            forward_auth::set_allowlist(&c, &id, &emails, &groups, &domains).await
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, _, cx| {
                this.saving = false;
                match result {
                    Ok(()) => {
                        sonner::success("Access restrictions updated", None, cx);
                    }
                    Err(err) => {
                        sonner::error(api_message(&err), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

fn hint(text: &'static str) -> Div {
    div().text_xs().text_color(color::muted_foreground()).child(text)
}

fn field(label: &'static str, area: &Entity<TextareaState>, help: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(label))
        .child(Textarea::new(area).min_h(px(64.)))
        .child(hint(help))
}

impl Render for HandleForwardAuth {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let enabled = self.enabled;
        let requirements = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().font_weight(FontWeight::MEDIUM).child("Requirements"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .pl_4()
                    .text_sm()
                    .child("1. The authentication proxy container must be deployed and running on this app's server. Configure it under Settings → SSO → Application Authentication.")
                    .child("2. This domain must share the same base domain as the authentication domain (e.g. app.acme.com and auth.acme.com)."),
            );

        let toggle_row = div()
            .flex()
            .items_center()
            .justify_between()
            .mt_2()
            .p_4()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).child("Protect this domain with SSO"))
                    .child(hint(if enabled {
                        "Visitors must log in via your identity provider."
                    } else {
                        "The domain is publicly accessible."
                    })),
            )
            .child(switch(
                "forward-auth-switch",
                enabled,
                self.pending,
                cx.listener(move |this, _, window, cx| this.toggle(!enabled, window, cx)),
            ));

        let allowlist = self.allowlist.clone().filter(|_| enabled).map(|[emails, groups, domains]| {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .p_4()
                .rounded(radius::lg())
                .border_1()
                .border_color(color::border())
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child("Access restrictions"))
                        .child(hint("Applies to every SSO-protected domain of this application and its preview deployments. Leave all empty to allow any authenticated user. If more than one list is set, users must match all of them.")),
                )
                .child(field(
                    "Allowed emails",
                    &emails,
                    "Must match exactly what your identity provider sends (case-sensitive). Only reliable if your identity provider verifies emails; prefer groups when possible.",
                ))
                .child(field(
                    "Allowed groups",
                    &groups,
                    "Requires your identity provider to send a groups claim (add the groups scope to the SSO provider).",
                ))
                .child(field(
                    "Allowed email domains",
                    &domains,
                    "acme.com matches only that domain; .acme.com also matches its subdomains.",
                ))
                .child(
                    div().flex().justify_end().child(
                        Button::new("forward-auth-save")
                            .loading(self.saving)
                            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
                            .child("Save"),
                    ),
                )
        });

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(alert_block(AlertType::Warning, requirements))
            .child(toggle_row)
            .children(allowlist)
            .child(
                div().flex().justify_end().child(
                    Button::new("forward-auth-close")
                        .variant(Variant::Outline)
                        .on_click(|_, window, cx| window.close_dialog(cx))
                        .child("Close"),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::to_list;

    #[test]
    fn splits_lines_and_commas() {
        assert_eq!(to_list("a@x.com\n b@x.com, c@x.com,,\n"), vec!["a@x.com", "b@x.com", "c@x.com"]);
        assert!(to_list("  \n").is_empty());
    }
}
