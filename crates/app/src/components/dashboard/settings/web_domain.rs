//! ≈ `components/dashboard/settings/web-domain.tsx`: tarxeta "Server Domain" (dominio do
//! panel, HTTPS e certificado).

use dokploy_api::routers::settings;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::servers::actions::fix_certificate_conflicts::show_certificate_conflicts_hint;
use super::web_server_settings::{self, WebServerSettingsQuery};
use crate::components::dashboard::application::domains::handle_domain::{INVALID_HOSTNAME_MESSAGE, valid_hostname};
use crate::components::dashboard::shared::form;
use crate::components::dashboard::shared::select_field::{self, State as SelectState};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::switch::switch;
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::utils::api;

const CERTIFICATES: [(&str, &str); 2] = [("none", "None"), ("letsencrypt", "Let's Encrypt")];

#[derive(Default)]
struct Errors {
    domain: Option<&'static str>,
    email: Option<&'static str>,
}

pub struct WebDomain {
    settings: Entity<WebServerSettingsQuery>,
    domain: Entity<InputState>,
    email: Entity<InputState>,
    https: bool,
    certificate: Entity<SelectState>,
    errors: Errors,
    pending: bool,
    /// Xa se copiaron os datos ao formulario (`form.reset(data)`).
    loaded: bool,
    _subs: Vec<Subscription>,
}

impl WebDomain {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = web_server_settings::get(cx);
        let domain = cx.new(|cx| InputState::new(window, cx).placeholder("dokploy.com"));
        let email = cx.new(|cx| InputState::new(window, cx).placeholder("Dp4kz@example.com"));
        let certificate = select_field::state("none", CERTIFICATES, window, cx);
        let subs = vec![
            cx.observe_in(&settings, window, |this, _, window, cx| this.reset(window, cx)),
            cx.subscribe(&domain, |_, _, _: &InputEvent, cx| cx.notify()),
        ];
        let mut this = Self {
            settings,
            domain,
            email,
            https: false,
            certificate,
            errors: Errors::default(),
            pending: false,
            loaded: false,
            _subs: subs,
        };
        this.reset(window, cx);
        this
    }

    /// `useEffect(() => form.reset(data), [data])`
    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(data) = self.settings.read(cx).data.clone() else { return };
        self.loaded = true;
        self.domain.update(cx, |s, cx| s.set_value(data.host.clone().unwrap_or_default(), window, cx));
        self.email.update(cx, |s, cx| s.set_value(data.lets_encrypt_email.clone().unwrap_or_default(), window, cx));
        self.https = data.https.unwrap_or(false);
        let certificate = data.certificate_type.clone().unwrap_or_else(|| "none".into());
        select_field::set_value(&self.certificate, &certificate, window, cx);
        cx.notify();
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let domain = form::value(&self.domain, cx).trim().to_lowercase();
        let email = form::value(&self.email, cx).trim().to_string();
        let certificate = select_field::value(&self.certificate, cx);
        let certificate = if certificate.is_empty() { "none".to_string() } else { certificate };
        // Baleiro borra o dominio e volve ao acceso só por IP.
        self.errors = Errors {
            domain: (!domain.is_empty() && !valid_hostname(&domain)).then_some(INVALID_HOSTNAME_MESSAGE),
            email: (!domain.is_empty() && self.https && certificate == "letsencrypt" && email.is_empty())
                .then_some("LetsEncrypt email is required when certificate type is letsencrypt"),
        };
        cx.notify();
        if self.errors.domain.is_some() || self.errors.email.is_some() {
            return;
        }
        self.pending = true;
        let https = self.https;
        let request = api::call(cx, move |c| async move {
            settings::assign_domain_server(&c, &domain, &email, &certificate, https).await
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(conflicts) => {
                        web_server_settings::refetch(cx);
                        sonner::success("Domain Assigned", None, cx);
                        show_certificate_conflicts_hint(&conflicts, window, cx);
                    }
                    Err(_) => {
                        sonner::error("Error assigning the domain", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for WebDomain {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let host = self.settings.read(cx).data.as_ref().and_then(|d| d.host.clone()).unwrap_or_default();
        let has_changed = self.loaded && form::value(&self.domain, cx) != host;

        let header = div()
            .flex()
            .flex_col()
            .gap_1()
            .p_6()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .items_center()
                    .text_xl()
                    .font_weight(FontWeight::MEDIUM)
                    .child(icon(Lucide::Globe).size_6().text_color(color::muted_foreground()))
                    .child("Server Domain"),
            )
            .child(card::description("Add a domain to your server application."));

        let https_box = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .w_full()
            .p_3()
            .mt_4()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .shadow_xs()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(form::label("HTTPS"))
                    .child(form::description("Automatically provision SSL Certificate.")),
            )
            .child(switch(
                "web-domain-https",
                self.https,
                false,
                cx.listener(|this, _, _, cx| {
                    this.https = !this.https;
                    cx.notify();
                }),
            ));

        let form_el = div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .child(
                div()
                    .flex()
                    .gap_4()
                    .child(div().flex_1().min_w_0().child(form::item(
                        form::label("Domain"),
                        form::input(&self.domain),
                        None,
                        self.errors.domain.map(Into::into),
                    )))
                    .child(div().flex_1().min_w_0().child(form::item(
                        form::label("Let's Encrypt Email"),
                        form::input(&self.email),
                        None,
                        self.errors.email.map(Into::into),
                    ))),
            )
            .child(https_box)
            .when(self.https, |el| {
                el.child(form::item(
                    form::label("Certificate Provider"),
                    select_field::select(&self.certificate, "Select a certificate"),
                    None,
                    None,
                ))
            })
            .child(
                div().flex().w_full().justify_end().child(
                    Button::new("web-domain-save")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child("Save"),
                ),
            );

        div().w_full().child(
            card::sidebar_card().p_2p5().rounded(radius::xl()).child(
                card::inner().child(header).child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .px_6()
                        .py_6()
                        .border_t_1()
                        .border_color(color::border())
                        .when(has_changed, |el| {
                            el.child(alert_block(
                                AlertType::Warning,
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(div().font_weight(FontWeight::MEDIUM).child("⚠️ Important: URL Change Impact"))
                                    .child("If you change the Dokploy Server URL make sure to update your Github Apps to keep the auto-deploy working and preview deployments working."),
                            ))
                        })
                        .child(form_el),
                ),
            ),
        )
    }
}
