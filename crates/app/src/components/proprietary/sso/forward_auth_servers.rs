//! ≈ `components/proprietary/sso/forward-auth-servers.tsx` (`ForwardAuthServers`): un
//! dominio de autenticación e un proxy (oauth2-proxy) por servidor.
//!
//! v0.31.8: `forwardAuth.setAuthDomain` aínda non devolve `certificateConflicts`, así que
//! non hai o `showCertificateConflictsHint` de canary.

use std::collections::HashMap;
use std::rc::Rc;

use dokploy_api::routers::proprietary::forward_auth::{self, Provider, ServerStatus};
use dokploy_api::routers::{domain, settings};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::domains::dns_helper_modal::{DnsDomain, dns_helper_button};
use crate::components::dashboard::application::form;
use crate::components::dashboard::settings::servers::{OnChange, ui};
use crate::components::dashboard::shared::{form as shared_form, select_field};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::select::{Select, SelectEvent};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::utils::api;

const CERT_OPTIONS: [(&str, &str); 3] = [
    ("none", "None (HTTP)"),
    ("letsencrypt", "Let's Encrypt"),
    ("custom", "Custom Resolver"),
];

/// `keyOf(serverId)`
fn key_of(server_id: Option<&str>) -> String {
    server_id.unwrap_or("local").to_string()
}

/// `DomainForm` dun servidor.
struct DomainForm {
    host: Entity<InputState>,
    https: bool,
    /// `none` | `letsencrypt` | `custom` (o `Select` garda o valor).
    certificate: Entity<Select>,
    custom_cert_resolver: Entity<InputState>,
}

/// Valores do formulario no momento de gardar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DomainValues {
    pub host: String,
    pub https: bool,
    pub certificate_type: String,
    pub custom_cert_resolver: String,
}

/// Validación de `handleSaveDomain` antes de chamar á API.
pub fn validate(f: &DomainValues) -> Result<(), &'static str> {
    if f.host.trim().is_empty() {
        return Err("Enter an auth domain first");
    }
    if f.certificate_type == "custom" && f.custom_cert_resolver.trim().is_empty() {
        return Err("Enter the custom certificate resolver");
    }
    Ok(())
}

/// `saveAuthDomain(...)`: valida e garda; `Err` co texto do toast.
async fn save_domain(
    client: &dokploy_api::Client,
    server_id: Option<&str>,
    f: &DomainValues,
) -> Result<(), String> {
    validate(f).map_err(str::to_string)?;
    let resolver = Some(f.custom_cert_resolver.trim()).filter(|r| !r.is_empty());
    forward_auth::set_auth_domain(client, server_id, f.host.trim(), f.https, &f.certificate_type, resolver)
        .await
        .map_err(|e| {
            let msg = format!("{e:#}");
            if msg.is_empty() { "Error saving auth domain".into() } else { msg }
        })
}

pub struct ForwardAuthServers {
    /// `forwardAuth.serverStatus` (`None` = `isPending`).
    servers: Option<Vec<ServerStatus>>,
    /// `settings.getIp`
    host_ip: Option<String>,
    forms: HashMap<String, DomainForm>,
    is_removing: bool,
    is_generating: bool,
    _subs: Vec<Subscription>,
}

impl ForwardAuthServers {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let ip = api::call(cx, |c| async move { settings::get_ip(&c).await });
        cx.spawn(async move |this, cx| {
            let ip = ip.await.ok().filter(|ip| !ip.is_empty());
            this.update(cx, |this, cx| {
                this.host_ip = ip;
                cx.notify();
            })
            .ok();
        })
        .detach();
        let mut this = Self {
            servers: None,
            host_ip: None,
            forms: HashMap::new(),
            is_removing: false,
            is_generating: false,
            _subs: Vec::new(),
        };
        this.refetch(window, cx);
        this
    }

    fn refetch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let request = api::call(cx, |c| async move { forward_auth::server_status(&c).await });
        cx.spawn_in(window, async move |this, cx| {
            let servers = request.await.unwrap_or_default();
            this.update_in(cx, |this, window, cx| {
                // `useEffect([servers])`: só se crean os formularios que aínda non existen.
                for srv in &servers {
                    let key = key_of(srv.server_id.as_deref());
                    if !this.forms.contains_key(&key) {
                        let form = this.new_form(srv, window, cx);
                        this.forms.insert(key, form);
                    }
                }
                this.servers = Some(servers);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn new_form(&mut self, srv: &ServerStatus, window: &mut Window, cx: &mut Context<Self>) -> DomainForm {
        let host = form::input_state("auth.acme.com", window, cx);
        form::set_input(&host, srv.auth_domain.clone().unwrap_or_default(), window, cx);
        let resolver = form::input_state("Enter your custom certificate resolver", window, cx);
        form::set_input(&resolver, srv.custom_cert_resolver.clone().unwrap_or_default(), window, cx);
        let https = srv.https.unwrap_or(true);
        let cert = srv.certificate_type.clone().unwrap_or_else(|| "letsencrypt".into());
        // `value={f?.https ? f.certificateType : "none"}`
        let shown = if https { cert } else { "none".into() };
        let certificate = cx.new(|_| {
            Select::new(shown, 280.)
                .placeholder("Select a certificate provider")
                .options(CERT_OPTIONS)
        });
        let key = key_of(srv.server_id.as_deref());
        self._subs.push(cx.observe(&host, |_, _, cx| cx.notify()));
        self._subs.push(cx.subscribe(&certificate, move |this, select, _: &SelectEvent, cx| {
            let v = select.read(cx).value().to_string();
            if let Some(f) = this.forms.get_mut(&key) {
                f.https = v != "none";
            }
            cx.notify();
        }));
        DomainForm {
            host,
            https,
            certificate,
            custom_cert_resolver: resolver,
        }
    }

    fn values(&self, key: &str, cx: &App) -> Option<DomainValues> {
        let f = self.forms.get(key)?;
        Some(DomainValues {
            host: f.host.read(cx).value().to_string(),
            https: f.https,
            certificate_type: f.certificate.read(cx).value().to_string(),
            custom_cert_resolver: f.custom_cert_resolver.read(cx).value().to_string(),
        })
    }

    /// `handleGenerateDomain`: dominio sslip.io, sen HTTPS.
    fn generate_domain(&mut self, server_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.is_generating = true;
        let sid = server_id.clone();
        let request = api::call(cx, move |c| async move { domain::generate_domain(&c, "auth", sid.as_deref()).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.is_generating = false;
                match result {
                    Ok(host) => {
                        if let Some(f) = this.forms.get_mut(&key_of(server_id.as_deref())) {
                            f.https = false;
                            form::set_input(&f.host, host, window, cx);
                            f.certificate.update(cx, |s, cx| s.set_value("none", cx));
                        }
                    }
                    Err(err) => {
                        let msg = ui::message(&err);
                        sonner::error(if msg.is_empty() { "Error generating domain".into() } else { msg }, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// `handleRemove`
    fn remove(&mut self, server_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.is_removing = true;
        let request = api::call(cx, move |c| async move { forward_auth::remove_on_server(&c, server_id.as_deref()).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.is_removing = false;
                match result {
                    Ok(()) => {
                        this.refetch(window, cx);
                        sonner::success("Authentication proxy removed", None, cx);
                    }
                    Err(err) => {
                        let msg = ui::message(&err);
                        sonner::error(if msg.is_empty() { "Error removing proxy".into() } else { msg }, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn status_badge(status: &str) -> Div {
        let base = div()
            .flex()
            .items_center()
            .gap_1()
            .rounded_full()
            .border_1()
            .px_2p5()
            .py_0p5()
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap();
        match status {
            "running" => base
                .border_color(color::alpha(color::emerald_500(), 0.4))
                .text_color(color::emerald_500())
                .child(icon(Lucide::ShieldCheck).size_3())
                .child("Running"),
            "stopped" => base
                .border_color(gpui_kit::transparent_black())
                .bg(color::secondary())
                .child(icon(Lucide::ShieldOff).size_3())
                .child("Not deployed"),
            _ => {
                let amber: Hsla = rgb(0xfe9a00).into();
                base.border_color(color::alpha(amber, 0.4))
                    .text_color(amber)
                    .child(icon(Lucide::CircleQuestionMark).size_3())
                    .child("Unknown")
            }
        }
    }

    fn server_card(&self, index: usize, srv: &ServerStatus, cx: &mut Context<Self>) -> Div {
        let key = key_of(srv.server_id.as_deref());
        let Some(f) = self.forms.get(&key) else { return div() };
        let host = f.host.read(cx).value().to_string();
        let cert = f.certificate.read(cx).value().to_string();
        let server_id = srv.server_id.clone();
        let this = cx.entity().downgrade();
        let server_ip = srv.ip_address.clone().or_else(|| self.host_ip.clone());
        div()
            .flex()
            .flex_col()
            .gap_3()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .p_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(srv.name.clone()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(Self::status_badge(&srv.status))
                            .when(srv.status == "running", |el| {
                                let (this, sid) = (this.clone(), server_id.clone());
                                el.child(
                                    Button::new(("remove-proxy", index))
                                        .variant(Variant::Ghost)
                                        .size(Size::Sm)
                                        .loading(self.is_removing)
                                        .on_click(move |_, window, cx| {
                                            let (this, sid) = (this.clone(), sid.clone());
                                            dialog_action::confirm_destructive(
                                                window,
                                                cx,
                                                "Remove authentication proxy",
                                                "Domains on this server protected with SSO will stop requiring authentication until re-enabled. Continue?",
                                                move |window, cx| {
                                                    let sid = sid.clone();
                                                    this.update(cx, |this, cx| this.remove(sid, window, cx)).ok();
                                                },
                                            );
                                        })
                                        .child("Remove"),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(260.))
                            .gap_1()
                            .child(div().text_xs().font_weight(FontWeight::MEDIUM).child("Auth domain"))
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(div().flex_1().child(form::text_input(&f.host).font_family("monospace")))
                                    .when(!host.is_empty() && !host.contains("sslip.io"), |el| {
                                        el.child(dns_helper_button(
                                            ("forward-auth-dns", index),
                                            DnsDomain {
                                                host: host.clone(),
                                                https: f.https,
                                                path: None,
                                            },
                                            server_ip,
                                        ))
                                    })
                                    .child({
                                        let sid = server_id.clone();
                                        Button::new(("generate-auth-domain", index))
                                            .variant(Variant::Secondary)
                                            .size(Size::Icon)
                                            .loading(self.is_generating)
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.generate_domain(sid.clone(), window, cx)
                                            }))
                                            .when(!self.is_generating, |b| {
                                                b.child(icon(Lucide::Dices).text_color(color::muted_foreground()))
                                            })
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_xs().font_weight(FontWeight::MEDIUM).child("Certificate provider"))
                            .child(f.certificate.clone()),
                    ),
            )
            .when(cert == "custom" && f.https, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().font_weight(FontWeight::MEDIUM).child("Custom certificate resolver"))
                        .child(form::text_input(&f.custom_cert_resolver)),
                )
            })
            .child(
                div().flex().justify_end().child({
                    let (sid, name) = (server_id.clone(), srv.name.clone());
                    Button::new(("deploy-proxy", index))
                        .size(Size::Sm)
                        .disabled(host.trim().is_empty())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_deploy(sid.clone(), name.clone(), window, cx)
                        }))
                        .child("Deploy")
                }),
            )
            .when_some(srv.callback_url.clone(), |el, url| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().font_weight(FontWeight::MEDIUM).child("Callback URL (register once in your IdP)"))
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(div().flex_1().child(shared_form::disabled_input(url.clone(), false)))
                                .child(
                                    Button::new(("copy-callback", index))
                                        .variant(Variant::Outline)
                                        .size(Size::Icon)
                                        .on_click(move |_, _, cx| ui::copy(url.clone(), "Callback URL copied", cx))
                                        .child(icon(Lucide::Copy)),
                                ),
                        ),
                )
            })
    }

    /// `setDeployTarget({ serverId, name })`
    fn open_deploy(&mut self, server_id: Option<String>, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(values) = self.values(&key_of(server_id.as_deref()), cx) else { return };
        let weak = cx.entity().downgrade();
        let on_deployed: OnChange = Rc::new(move |window, cx| {
            weak.update(cx, |this, cx| this.refetch(window, cx)).ok();
        });
        let view = cx.new(|cx| DeployDialog::new(server_id, values, on_deployed, window, cx));
        window.open_dialog(cx, move |dialog, _, _| {
            let name = name.clone();
            dialog
                .w(px(512.))
                .title(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Deploy authentication proxy"))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::NORMAL)
                                .text_color(color::muted_foreground())
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .gap_1()
                                        .child("Deploy the SSO proxy on")
                                        .child(div().font_weight(FontWeight::MEDIUM).child(name))
                                        .child("using an OIDC provider."),
                                ),
                        ),
                )
                .child(view.clone())
        });
    }
}

impl Render for ForwardAuthServers {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.servers.clone() {
            None => div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .py_6()
                .text_color(color::muted_foreground())
                .child(ui::spin("forward-auth-loading", icon(Lucide::LoaderCircle).size_5()))
                .child(div().text_sm().child("Checking servers...")),
            Some(servers) => div()
                .flex()
                .flex_col()
                .gap_4()
                .children(servers.iter().enumerate().map(|(i, s)| self.server_card(i, s, cx))),
        };
        // `Card className="bg-transparent"`
        div()
            .flex()
            .flex_col()
            .rounded(radius::xl())
            .border_1()
            .border_color(color::alpha(color::foreground(), 0.1))
            .text_sm()
            .child(
                card::card_header()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xl()
                            .font_weight(FontWeight::MEDIUM)
                            .child(icon(Lucide::ShieldCheck).size_5())
                            .child("Application Authentication"),
                    )
                    .child(card::description(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                "Each server has its own authentication domain and proxy. Set an auth domain (e.g. auth.acme.com) per server, register its callback URL once in your identity provider, then deploy the proxy. Apps on that server under the same base domain are then one click to protect.",
                            )
                            .child(div().font_weight(FontWeight::MEDIUM).child(
                                "Only OIDC providers are supported — SAML is not compatible with the forward-auth proxy.",
                            )),
                    )),
            )
            .child(card::card_content().child(content))
    }
}

/// O `Dialog` "Deploy authentication proxy" (escoller provedor OIDC e despregar).
struct DeployDialog {
    server_id: Option<String>,
    values: DomainValues,
    /// `forwardAuth.listProviders` (`enabled: !!deployTarget`).
    providers: Vec<Provider>,
    provider: Entity<select_field::State>,
    pending: bool,
    on_deployed: OnChange,
    _subs: Vec<Subscription>,
}

impl DeployDialog {
    fn new(
        server_id: Option<String>,
        values: DomainValues,
        on_deployed: OnChange,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let provider = select_field::state("", Vec::<(String, String)>::new(), window, cx);
        let subs = vec![cx.observe(&provider, |_, _, cx| cx.notify())];
        let request = api::call(cx, |c| async move { forward_auth::list_providers(&c).await });
        cx.spawn_in(window, async move |this, cx| {
            let providers = request.await.unwrap_or_default();
            this.update_in(cx, |this, window, cx| {
                // `SelectItem`: providerId e o issuer debaixo.
                let options = providers.iter().map(|p| (p.provider_id.clone(), format!("{} · {}", p.provider_id, p.issuer)));
                select_field::set_options(&this.provider, options, window, cx);
                this.providers = providers;
                cx.notify();
            })
            .ok();
        })
        .detach();
        Self {
            server_id,
            values,
            providers: Vec::new(),
            provider,
            pending: false,
            on_deployed,
            _subs: subs,
        }
    }

    /// `handleDeploy`: garda o dominio e desprega.
    fn deploy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let provider_id = select_field::value(&self.provider, cx);
        if provider_id.is_empty() {
            sonner::error("Select an SSO provider first", cx);
            return;
        }
        self.pending = true;
        let (server_id, values) = (self.server_id.clone(), self.values.clone());
        let request = api::call(cx, move |c| async move {
            Ok(match save_domain(&c, server_id.as_deref(), &values).await {
                Err(msg) => Err(msg),
                Ok(()) => forward_auth::deploy_on_server(&c, server_id.as_deref(), &provider_id).await.map_err(|e| {
                    let msg = format!("{e:#}");
                    if msg.is_empty() { "Error deploying proxy".into() } else { msg }
                }),
            })
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await.unwrap_or_else(|e| Err(format!("{e:#}")));
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        (this.on_deployed)(window, cx);
                        sonner::success("Authentication proxy deployed", None, cx);
                        window.close_dialog(cx);
                    }
                    Err(msg) => {
                        sonner::error(msg, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
}

impl Render for DeployDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_providers = !self.providers.is_empty();
        let selected = !select_field::value(&self.provider, cx).is_empty();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when(!has_providers, |el| {
                el.child(alert_block(
                    AlertType::Warning,
                    "No SSO providers configured. Add an OIDC provider above first.",
                ))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .py_2()
                    .child(form::label("Identity provider"))
                    .child(select_field::select(&self.provider, "Select an SSO provider").disabled(!has_providers)),
            )
            .child(
                div().flex().justify_end().child(
                    Button::new("deploy-forward-auth")
                        .loading(self.pending)
                        .disabled(!has_providers || !selected)
                        .on_click(cx.listener(|this, _, window, cx| this.deploy(window, cx)))
                        .child("Deploy"),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{DomainValues, key_of, validate};

    #[test]
    fn domain_validation() {
        let mut f = DomainValues {
            host: " ".into(),
            https: true,
            certificate_type: "letsencrypt".into(),
            custom_cert_resolver: String::new(),
        };
        assert_eq!(validate(&f), Err("Enter an auth domain first"));
        f.host = "auth.acme.com".into();
        assert_eq!(validate(&f), Ok(()));
        f.certificate_type = "custom".into();
        assert_eq!(validate(&f), Err("Enter the custom certificate resolver"));
        assert_eq!(key_of(None), "local");
        assert_eq!(key_of(Some("s1")), "s1");
    }
}
