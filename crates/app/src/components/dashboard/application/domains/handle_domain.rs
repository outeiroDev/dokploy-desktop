//! ≈ `domains/handle-domain.tsx` (`AddDomain`): diálogo para crear ou editar un dominio
//! (host, rutas, porto, entrypoint, HTTPS e certificado, middlewares e, en compose, o servizo).

use std::collections::HashMap;

use dokploy_api::routers::domain;
use dokploy_api::schema::domain::{DomainInput, DomainRestriction};
use dokploy_api::schema::service::ServiceOne;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::compose_services::{ComposeServices, api_message};
use super::redeploy_hint::{COMPOSE_REDEPLOY_TOAST, compose_redeploy_alert};
use crate::components::compat_sst::select::SelectOption as Opt;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::components::ui::switch::switch;
use crate::globals::{color, radius};
use crate::router::{self, Route, Settings};
use crate::utils::{Callback, api};

/// `INVALID_HOSTNAME_MESSAGE` (`packages/server/src/utils/hostname-validation.ts`).
pub const INVALID_HOSTNAME_MESSAGE: &str = "Invalid domain name. Use only letters, numbers, hyphens and dots (e.g. example.com). Underscores are not allowed.";

/// `VALID_HOSTNAME_REGEX`: etiquetas RFC 1123 (letras, díxitos e guións, sen guión nos
/// extremos, ata 63 caracteres) separadas por puntos.
pub fn valid_hostname(host: &str) -> bool {
    !host.is_empty()
        && host.split('.').all(|label| {
            let bytes = label.as_bytes();
            (1..=63).contains(&bytes.len())
                && bytes.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'-')
                && bytes[0] != b'-'
                && bytes[bytes.len() - 1] != b'-'
        })
}

/// Validación do campo `host` do esquema `domain` de zod.
pub fn validate_host(raw: &str) -> Result<String, &'static str> {
    if raw.is_empty() {
        return Err("Add a hostname");
    }
    if raw != raw.trim() {
        return Err("Domain name cannot have leading or trailing spaces");
    }
    if !valid_hostname(raw) {
        return Err(INVALID_HOSTNAME_MESSAGE);
    }
    Ok(raw.to_string())
}

/// Tipo do dominio (`domainType`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DomainType {
    Application,
    Compose,
}

impl DomainType {
    fn as_str(self) -> &'static str {
        match self {
            Self::Application => "application",
            Self::Compose => "compose",
        }
    }
}

/// Props de `AddDomain`.
#[derive(Clone)]
pub struct Target {
    pub id: String,
    pub domain_type: DomainType,
    /// `application.one` / `compose.one` (appName e serverId).
    pub service: ServiceOne,
}

/// `showCertificateConflictsHint(hosts)` (`fix-certificate-conflicts.tsx`).
pub fn show_certificate_conflicts_hint(hosts: &[String], window: &mut Window, cx: &mut App) {
    if hosts.is_empty() {
        return;
    }
    let described = if hosts.len() <= 3 { hosts.join(", ") } else { format!("{} hosts", hosts.len()) };
    window.push_notification(
        Notification::warning("Use Fix Certificate Conflicts in this server's Traefik actions to remove it.")
            .title(format!("An old Let's Encrypt certificate is still served for {described}")),
        cx,
    );
}

/// Abre o diálogo. `domain_id` = `None` crea; `Some` edita.
pub fn open(target: Target, domain_id: Option<String>, on_saved: Callback, window: &mut Window, cx: &mut App) {
    let description = if domain_id.is_some() {
        "In this section you can edit a domain"
    } else {
        "In this section you can add domains"
    };
    let view = cx.new(|cx| HandleDomain::new(target, domain_id, on_saved, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w(px(672.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Domain"))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child(description),
                    ),
            )
            .child(
                div()
                    .id("domain-form-scroll")
                    .max_h(window.viewport_size().height * 0.75)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}

pub struct HandleDomain {
    target: Target,
    domain_id: Option<String>,
    services: Option<Entity<ComposeServices>>,
    host: Entity<InputState>,
    path: Entity<InputState>,
    internal_path: Entity<InputState>,
    port: Entity<InputState>,
    entrypoint: Entity<InputState>,
    resolver: Entity<InputState>,
    middleware: Entity<InputState>,
    certificate: Entity<SelectState<Vec<Opt>>>,
    certificate_value: Option<String>,
    strip_path: bool,
    use_custom_entrypoint: bool,
    https: bool,
    https_dirty: bool,
    middlewares: Vec<String>,
    /// `domain.restriction`: `None` mentres carga, `Some(None)` sen restricións.
    restriction: Option<Option<DomainRestriction>>,
    /// `domain.canGenerateTraefikMeDomains`: a IP (baleira = non se pode).
    can_generate: bool,
    generating: bool,
    pending: bool,
    error: Option<SharedString>,
    errors: HashMap<&'static str, &'static str>,
    on_saved: Callback,
    _subscriptions: Vec<Subscription>,
}

impl HandleDomain {
    fn new(
        target: Target,
        domain_id: Option<String>,
        on_saved: Callback,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = |placeholder: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let host = input("api.dokploy.com", window, cx);
        let path = input("/", window, cx);
        let internal_path = input("/", window, cx);
        let port = input("3000", window, cx);
        let entrypoint = input("Enter entrypoint name manually", window, cx);
        let resolver = input("e.g. myresolver", window, cx);
        let middleware = input("e.g., rate-limit@file, auth@file", window, cx);
        let certificate = cx.new(|cx| {
            SelectState::new(
                vec![
                    Opt::new("None", "none"),
                    Opt::new("Let's Encrypt", "letsencrypt"),
                    Opt::new("Custom Resolver", "custom"),
                ],
                None,
                window,
                cx,
            )
        });
        let services = (target.domain_type == DomainType::Compose)
            .then(|| cx.new(|cx| ComposeServices::new(target.id.clone(), true, window, cx)));

        let mut subscriptions = vec![
            // O host repíntase ao escribir (avisos de sslip.io).
            cx.subscribe(&host, |_, _, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    cx.notify();
                }
            }),
            // Fóra de "custom" bórrase o resolver.
            cx.subscribe_in(&certificate, window, |this, _, event: &SelectEvent<Vec<Opt>>, window, cx| {
                let SelectEvent::Confirm(value) = event;
                this.certificate_value = value.clone();
                if value.as_deref() != Some("custom") {
                    this.resolver.update(cx, |i, cx| i.set_value("", window, cx));
                }
                cx.notify();
            }),
            // Enter engade o middleware.
            cx.subscribe_in(&middleware, window, |this, _, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.add_middleware(window, cx);
                }
            }),
        ];
        if let Some(services) = &services {
            subscriptions.push(cx.observe(services, |_, _, cx| cx.notify()));
        }

        // `domain.one` → `form.reset(...)`
        if let Some(id) = domain_id.clone() {
            let request = api::call(cx, move |c| async move { domain::one(&c, &id).await });
            cx.spawn_in(window, async move |this, cx| {
                if let Ok(d) = request.await {
                    this.update_in(cx, |this, window, cx| this.fill(d, window, cx)).ok();
                }
            })
            .detach();
        }

        // `domain.restriction`: se esixe HTTPS, os novos empezan con HTTPS + Let's Encrypt.
        let restriction = api::call(cx, |c| async move { domain::restriction(&c).await });
        let creating = domain_id.is_none();
        cx.spawn_in(window, async move |this, cx| {
            let restriction = restriction.await.ok().flatten();
            this.update_in(cx, |this, window, cx| {
                if creating && restriction.as_ref().is_some_and(|r| r.require_https) && !this.https_dirty {
                    this.https = true;
                    this.set_certificate(Some("letsencrypt".into()), window, cx);
                }
                this.restriction = Some(restriction);
                cx.notify();
            })
            .ok();
        })
        .detach();

        let server_id = target.service.server_id.clone().unwrap_or_default();
        let can_generate = api::call(cx, move |c| async move {
            domain::can_generate_traefik_me_domains(&c, &server_id).await
        });
        cx.spawn(async move |this, cx| {
            let ip = can_generate.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                this.can_generate = !ip.is_empty();
                cx.notify();
            })
            .ok();
        })
        .detach();

        Self {
            target,
            domain_id,
            services,
            host,
            path,
            internal_path,
            port,
            entrypoint,
            resolver,
            middleware,
            certificate,
            certificate_value: None,
            strip_path: false,
            use_custom_entrypoint: false,
            https: false,
            https_dirty: false,
            middlewares: Vec::new(),
            restriction: None,
            can_generate: false,
            generating: false,
            pending: false,
            error: None,
            errors: HashMap::new(),
            on_saved,
            _subscriptions: subscriptions,
        }
    }

    fn fill(&mut self, d: dokploy_api::schema::domain::Domain, window: &mut Window, cx: &mut Context<Self>) {
        let set = |input: &Entity<InputState>, value: String, window: &mut Window, cx: &mut Context<Self>| {
            input.update(cx, |i, cx| i.set_value(value, window, cx));
        };
        set(&self.host, d.host.clone(), window, cx);
        set(&self.path, d.path.clone().unwrap_or_default(), window, cx);
        set(&self.internal_path, d.internal_path.clone().unwrap_or_default(), window, cx);
        set(&self.port, d.port.filter(|p| *p > 0).map(|p| p.to_string()).unwrap_or_default(), window, cx);
        set(&self.entrypoint, d.custom_entrypoint.clone().unwrap_or_default(), window, cx);
        set(&self.resolver, d.custom_cert_resolver.clone().unwrap_or_default(), window, cx);
        self.strip_path = d.strip_path;
        self.use_custom_entrypoint = d.custom_entrypoint.as_deref().is_some_and(|e| !e.is_empty());
        self.https = d.https;
        self.middlewares = d.middlewares.clone().unwrap_or_default();
        self.set_certificate(d.certificate_type.clone(), window, cx);
        if let (Some(services), Some(name)) = (&self.services, d.service_name.clone()) {
            services.update(cx, |s, cx| s.set_value(name, window, cx));
        }
        cx.notify();
    }

    fn set_certificate(&mut self, value: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(v) = &value {
            self.certificate.update(cx, |s, cx| s.set_selected_value(v, window, cx));
        }
        self.certificate_value = value;
    }

    fn value(input: &Entity<InputState>, cx: &App) -> String {
        input.read(cx).value().to_string()
    }

    fn add_middleware(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = Self::value(&self.middleware, cx).trim().to_string();
        if !value.is_empty() && !self.middlewares.contains(&value) {
            self.middlewares.push(value);
            self.middleware.update(cx, |i, cx| i.set_value("", window, cx));
            cx.notify();
        }
    }

    /// `generateDomain({ appName, serverId })` → host.
    fn generate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.generating = true;
        cx.notify();
        let app_name = self.target.service.app_name.clone();
        let server_id = self.target.service.server_id.clone();
        let request = api::call(cx, move |c| async move {
            domain::generate_domain(&c, &app_name, server_id.as_deref()).await
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.generating = false;
                match result {
                    Ok(host) => this.host.update(cx, |i, cx| i.set_value(host, window, cx)),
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

    /// O `superRefine` do esquema `domain` + os campos.
    fn validate(&mut self, cx: &App) -> Option<DomainInput> {
        self.errors.clear();
        let host = match validate_host(&Self::value(&self.host, cx)) {
            Ok(h) => Some(h),
            Err(e) => {
                self.errors.insert("host", e);
                None
            }
        };
        let path = Some(Self::value(&self.path, cx)).filter(|p| !p.is_empty());
        let internal_path = Some(Self::value(&self.internal_path, cx)).filter(|p| !p.is_empty());
        let port_raw = Self::value(&self.port, cx);
        let port = if port_raw.trim().is_empty() {
            None
        } else {
            match port_raw.trim().parse::<i64>() {
                Ok(p) if p < 1 => {
                    self.errors.insert("port", "Port must be at least 1");
                    None
                }
                Ok(p) if p > 65535 => {
                    self.errors.insert("port", "Port must be 65535 or below");
                    None
                }
                Ok(p) => Some(p as u32),
                Err(_) => {
                    self.errors.insert("port", "Expected number, received nan");
                    None
                }
            }
        };
        let entrypoint = Some(Self::value(&self.entrypoint, cx)).filter(|e| !e.is_empty());
        let resolver = Some(Self::value(&self.resolver, cx)).filter(|r| !r.is_empty());
        let service_name = self.services.as_ref().map(|s| s.read(cx).value().to_string());

        if self.https && self.certificate_value.is_none() {
            self.errors.insert("certificateType", "Required");
        }
        if self.certificate_value.as_deref() == Some("custom") && resolver.is_none() {
            self.errors.insert("customCertResolver", "Required");
        }
        if self.target.domain_type == DomainType::Compose && service_name.as_deref().is_none_or(str::is_empty) {
            self.errors.insert("serviceName", "Required");
        }
        if self.strip_path && path.as_deref().is_none_or(|p| p == "/") {
            self.errors.insert(
                "stripPath",
                "Strip path can only be enabled when a path other than '/' is specified",
            );
        }
        if internal_path.as_deref().is_some_and(|p| p != "/" && !p.starts_with('/')) {
            self.errors.insert("internalPath", "Internal path must start with '/'");
        }
        if self.use_custom_entrypoint && entrypoint.is_none() {
            self.errors.insert("customEntrypoint", "Custom entry point must be specified");
        }
        if !self.errors.is_empty() {
            return None;
        }

        let domain_type = self.target.domain_type;
        Some(DomainInput {
            domain_id: self.domain_id.clone(),
            application_id: (domain_type == DomainType::Application).then(|| self.target.id.clone()),
            compose_id: (domain_type == DomainType::Compose).then(|| self.target.id.clone()),
            host: host?,
            path,
            internal_path,
            strip_path: self.strip_path,
            port,
            custom_entrypoint: if self.use_custom_entrypoint { entrypoint } else { None },
            https: self.https,
            certificate_type: self.certificate_value.clone(),
            custom_cert_resolver: resolver,
            service_name: service_name.filter(|s| !s.is_empty()),
            domain_type: domain_type.as_str().into(),
            middlewares: self.middlewares.clone(),
        })
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(input) = self.validate(cx) else {
            cx.notify();
            return;
        };
        self.pending = true;
        self.error = None;
        cx.notify();
        let editing = self.domain_id.is_some();
        let request = api::call(cx, move |c| async move {
            if editing {
                domain::update(&c, &input).await
            } else {
                domain::create(&c, &input).await
            }
        });
        let compose = self.target.domain_type == DomainType::Compose;
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(saved) => {
                        sonner::success(
                            if editing { "Domain Updated" } else { "Domain Created" },
                            compose.then(|| COMPOSE_REDEPLOY_TOAST.into()),
                            cx,
                        );
                        show_certificate_conflicts_hint(&saved.certificate_conflicts, window, cx);
                        (this.on_saved)(window, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        this.error = Some(api_message(&err).into());
                        sonner::error(
                            if editing { "Error updating the domain" } else { "Error creating the domain" },
                            cx,
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn message(&self, key: &str) -> Option<Div> {
        self.errors
            .get(key)
            .map(|e| div().text_sm().text_color(color::destructive()).child(*e))
    }

    /// `FormItem` vertical: etiqueta, descrición opcional, control e mensaxe.
    fn field(&self, key: &str, label: &'static str, description: Option<&'static str>, control: impl IntoElement) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(label_el(label))
            .when_some(description, |el, d| el.child(description_el(d)))
            .child(control)
            .children(self.message(key))
    }

    /// `FormItem className="flex flex-row items-center justify-between p-3 border rounded-lg shadow-xs"`
    fn switch_card(
        &self,
        key: &str,
        label: &'static str,
        description: impl IntoElement,
        checked: bool,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &Context<Self>,
    ) -> Div {
        div()
            .flex()
            .items_center()
            .justify_between()
            .p_3()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .shadow_xs()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(label_el(label))
                    .child(div().text_sm().text_color(color::muted_foreground()).child(description))
                    .children(self.message(key)),
            )
            .child(switch(
                SharedString::from(format!("domain-switch-{key}")),
                checked,
                false,
                cx.listener(move |this, _, window, cx| {
                    on_click(this, window, cx);
                    cx.notify();
                }),
            ))
    }
}

fn label_el(text: &'static str) -> Div {
    div().text_sm().font_weight(FontWeight::MEDIUM).child(text)
}

fn description_el(text: impl IntoElement) -> Div {
    div().text_sm().text_color(color::muted_foreground()).child(text)
}

/// Texto con ligazón primaria (`<Link className="text-primary">`).
fn link(id: &'static str, text: &'static str, route: Route) -> Stateful<Div> {
    div()
        .id(id)
        .text_color(color::primary())
        .cursor_pointer()
        .child(text)
        .on_click(move |_, window, cx| {
            window.close_dialog(cx);
            router::navigate(route.clone(), window, cx);
        })
}

impl Render for HandleDomain {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let host_value = Self::value(&self.host, cx);
        let sslip = host_value.contains("sslip.io");
        let restriction_loaded = self.restriction.is_some();
        let restriction = self.restriction.clone().flatten();
        let muted = color::muted_foreground();

        // Host
        let generate = (restriction_loaded && restriction.is_none()).then(|| {
            div()
                .id("generate-domain-tip")
                .tooltip(|window, cx| Tooltip::new("Generate sslip.io domain").build(window, cx))
                .child(
                    Button::new("generate-domain")
                        .variant(Variant::Secondary)
                        .loading(self.generating)
                        .on_click(cx.listener(|this, _, window, cx| this.generate(window, cx)))
                        .when(!self.generating, |b| b.child(icon(Lucide::Dices).text_color(muted))),
                )
        });
        let remote = self.target.service.server_id.is_some();
        let host_field = div()
            .flex()
            .flex_col()
            .gap_2()
            .when(!self.can_generate && sslip, |el| {
                el.child(alert_block(
                    AlertType::Warning,
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1()
                        .child("You need to set an IP address in your")
                        .child(link(
                            "server-ip-link",
                            if remote {
                                "Remote Servers -> Server -> Edit Server -> Update IP Address"
                            } else {
                                "Web Server -> Server -> Update Server IP"
                            },
                            Route::Settings(Settings::Server),
                        ))
                        .child("to make your sslip.io domain work."),
                ))
            })
            .when(sslip, |el| {
                el.child(alert_block(
                    AlertType::Info,
                    div()
                        .child(div().font_weight(FontWeight::BOLD).child("Note:"))
                        .child("sslip.io is a public HTTP service and does not support SSL/HTTPS. HTTPS and certificate options will not have any effect."),
                ))
            })
            .child(label_el("Host"))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().flex_1().child(Input::new(&self.host).h_10()))
                    .children(generate),
            )
            .when_some(restriction.clone(), |el, r| {
                el.child(description_el(format!(
                    "Allowed: {}{}",
                    r.patterns.join(", "),
                    if r.require_https { " (HTTPS required)" } else { "" }
                )))
            })
            .children(self.message("host"));

        // Certificado
        let certificate_description: AnyElement = match self.certificate_value.as_deref() {
            Some("none") => div()
                .flex()
                .flex_wrap()
                .gap_1()
                .child(div().font_weight(FontWeight::BOLD).child("None"))
                .child("serves TLS using any certificate you created in the")
                .child(link("certificates-link", "Certificates", Route::Settings(Settings::Certificates)))
                .child("section whose CN/SAN matches this host — Traefik selects it automatically via SNI.")
                .into_any_element(),
            Some("letsencrypt") => div()
                .flex()
                .flex_wrap()
                .gap_1()
                .child(div().font_weight(FontWeight::BOLD).child("Let's Encrypt"))
                .child("auto-provisions a certificate automatically for this host.")
                .into_any_element(),
            Some("custom") => div()
                .flex()
                .flex_wrap()
                .gap_1()
                .child(div().font_weight(FontWeight::BOLD).child("Custom Resolver"))
                .child("gets a certificate from a cert resolver you added to Traefik's static configuration (traefik.yml). For a certificate you uploaded, use None.")
                .into_any_element(),
            _ => "Select a certificate provider to see how TLS will be served for this host.".into_any_element(),
        };
        let https_fields = self.https.then(|| {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(self.field(
                    "certificateType",
                    "Certificate Provider",
                    None,
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(Select::new(&self.certificate).placeholder("Select a certificate provider"))
                        .child(description_el(certificate_description)),
                ))
                .when(self.certificate_value.as_deref() == Some("custom"), |el| {
                    el.child(self.field(
                        "customCertResolver",
                        "Resolver Name",
                        Some("The resolver's name in your Traefik static configuration, e.g. myresolver."),
                        Input::new(&self.resolver).h_10(),
                    ))
                })
        });

        // Middlewares
        let middlewares = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div().flex().items_center().gap_2().child(label_el("Middlewares")).child(
                    div()
                        .id("middlewares-help")
                        .flex()
                        .items_center()
                        .justify_center()
                        .size_4()
                        .rounded_full()
                        .bg(color::muted())
                        .text_size(px(10.))
                        .font_weight(FontWeight::BOLD)
                        .child("?")
                        .tooltip(|window, cx| {
                            Tooltip::new(
                                "Add Traefik middleware references. Middlewares must be defined in your Traefik configuration.",
                            )
                            .build(window, cx)
                        }),
                ),
            )
            .child(div().flex().flex_wrap().gap_2().mb_2().children(self.middlewares.iter().enumerate().map(
                |(ix, name)| {
                    badge(BadgeVariant::Secondary, name.clone()).child(
                        div()
                            .id(("remove-middleware", ix))
                            .ml_1()
                            .cursor_pointer()
                            .child(icon(Lucide::X).size_3())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if ix < this.middlewares.len() {
                                    this.middlewares.remove(ix);
                                }
                                cx.notify();
                            })),
                    )
                },
            )))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().flex_1().child(Input::new(&self.middleware).h_10()))
                    .child(
                        Button::new("add-middleware")
                            .variant(Variant::Secondary)
                            .on_click(cx.listener(|this, _, window, cx| this.add_middleware(window, cx)))
                            .child("Add"),
                    ),
            );

        let editing = self.domain_id.is_some();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .pr_1()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .when(self.target.domain_type == DomainType::Compose, |el| {
                el.child(div().mb_4().child(compose_redeploy_alert()))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .when_some(self.services.clone(), |el, services| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(services)
                                .children(self.message("serviceName")),
                        )
                    })
                    .child(host_field)
                    .child(self.field("path", "Path", None, Input::new(&self.path).h_10()))
                    .child(self.field(
                        "internalPath",
                        "Internal Path",
                        Some("The path where your application expects to receive requests internally (defaults to \"/\")"),
                        Input::new(&self.internal_path).h_10(),
                    ))
                    .child(self.switch_card(
                        "stripPath",
                        "Strip Path",
                        "Remove the external path from the request before forwarding to the application",
                        self.strip_path,
                        |this, _, _| this.strip_path = !this.strip_path,
                        cx,
                    ))
                    .child(self.field(
                        "port",
                        "Container Port",
                        Some("The port where your application is running inside the container (e.g., 3000 for Node.js, 80 for Nginx, 8080 for Java)"),
                        Input::new(&self.port).h_10(),
                    ))
                    .child(div().mt_4().child(self.switch_card(
                        "useCustomEntrypoint",
                        "Custom Entrypoint",
                        div()
                            .flex()
                            .flex_col()
                            .child("Use custom entrypoint for domain")
                            .child("\"web\" and/or \"websecure\" is used by default."),
                        self.use_custom_entrypoint,
                        |this, window, cx| {
                            this.use_custom_entrypoint = !this.use_custom_entrypoint;
                            if !this.use_custom_entrypoint {
                                this.entrypoint.update(cx, |i, cx| i.set_value("", window, cx));
                            }
                        },
                        cx,
                    )))
                    .when(self.use_custom_entrypoint, |el| {
                        el.child(self.field(
                            "customEntrypoint",
                            "Entrypoint Name",
                            None,
                            Input::new(&self.entrypoint).h_10(),
                        ))
                    })
                    .child(div().mt_4().child(self.switch_card(
                        "https",
                        "HTTPS",
                        "Automatically provision SSL Certificate.",
                        self.https,
                        |this, _, _| {
                            this.https = !this.https;
                            this.https_dirty = true;
                        },
                        cx,
                    )))
                    .children(https_fields)
                    .child(middlewares),
            )
            // DialogFooter
            .child(
                div().flex().justify_end().pt_4().child(
                    Button::new("submit-domain")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child(if editing { "Update" } else { "Create" }),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{INVALID_HOSTNAME_MESSAGE, valid_hostname, validate_host};

    #[test]
    fn hostname_rules_like_dokploy() {
        assert!(valid_hostname("api.dokploy.com"));
        assert!(valid_hostname("a-b.c1"));
        assert!(valid_hostname("localhost"));
        assert!(!valid_hostname("a_b.com"));
        assert!(!valid_hostname("-a.com"));
        assert!(!valid_hostname("a..com"));
        assert!(!valid_hostname("a.com."));
        assert_eq!(validate_host(""), Err("Add a hostname"));
        assert_eq!(validate_host(" a.com"), Err("Domain name cannot have leading or trailing spaces"));
        assert_eq!(validate_host("a_b.com"), Err(INVALID_HOSTNAME_MESSAGE));
    }
}
