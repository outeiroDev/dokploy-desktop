//! ≈ `components/dashboard/application/preview-deployments/add-preview-domain.tsx`:
//! crear ou editar o dominio dunha preview.

use dokploy_api::routers::{domain, preview_deployment};
use dokploy_api::schema::application::PreviewDeployment;
use dokploy_api::schema::domain::DomainRestriction;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Map, Value};

use crate::components::dashboard::application::form;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::select::Select;
use crate::components::ui::sonner;
use crate::globals::color;
use crate::utils::api;

pub struct AddPreviewDomain {
    preview_deployment_id: String,
    domain_id: Option<String>,
    preview: Option<PreviewDeployment>,
    /// `None` = cargando; `Some(None)` = sen restricións.
    restriction: Option<Option<DomainRestriction>>,
    host: Entity<InputState>,
    path: Entity<InputState>,
    port: Entity<InputState>,
    https: bool,
    certificate: Entity<Select>,
    host_error: Option<&'static str>,
    port_error: Option<&'static str>,
    error: Option<SharedString>,
    generating: bool,
    pending: bool,
    _sub: Subscription,
}

pub fn open(preview_deployment_id: String, domain_id: Option<String>, window: &mut Window, cx: &mut App) {
    let editing = domain_id.is_some();
    let view = cx.new(|cx| AddPreviewDomain::new(preview_deployment_id, domain_id, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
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
                            .child(if editing {
                                "In this section you can edit a domain"
                            } else {
                                "In this section you can add domains"
                            }),
                    ),
            )
            .child(view.clone())
    });
}

fn certificate_select(value: &str) -> Select {
    Select::new(value.to_string(), 624.)
        .placeholder("Select a certificate provider")
        .options([("none", "None"), ("letsencrypt", "Let's Encrypt")])
}

impl AddPreviewDomain {
    fn new(preview_deployment_id: String, domain_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let host = form::input_state("api.dokploy.com", window, cx);
        let sub = cx.subscribe(&host, |_, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                cx.notify();
            }
        });
        let preview_id = preview_deployment_id.clone();
        let preview = api::call(cx, move |c| async move { preview_deployment::one(&c, &preview_id).await });
        cx.spawn(async move |this, cx| {
            if let Ok(preview) = preview.await {
                this.update(cx, |this, cx| {
                    this.preview = Some(preview);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
        let restriction = api::call(cx, |c| async move { domain::restriction(&c).await });
        cx.spawn(async move |this, cx| {
            let restriction = restriction.await.ok().flatten();
            this.update(cx, |this, cx| {
                // Dominio novo con HTTPS obrigatorio: activalo de entrada.
                if this.domain_id.is_none() && restriction.as_ref().is_some_and(|r| r.require_https) {
                    this.https = true;
                    this.certificate.update(cx, |s, cx| {
                        *s = certificate_select("letsencrypt");
                        cx.notify();
                    });
                }
                this.restriction = Some(restriction);
                cx.notify();
            })
            .ok();
        })
        .detach();
        if let Some(id) = domain_id.clone() {
            let request = api::call(cx, move |c| async move { domain::one(&c, &id).await });
            cx.spawn_in(window, async move |this, cx| {
                if let Ok(d) = request.await {
                    this.update_in(cx, |this, window, cx| {
                        form::set_input(&this.host, d.host.clone(), window, cx);
                        form::set_input(&this.path, d.path.clone().unwrap_or_default(), window, cx);
                        form::set_input(&this.port, d.port.map(|p| p.to_string()).unwrap_or_default(), window, cx);
                        this.https = d.https;
                        let certificate = d.certificate_type.clone().unwrap_or_else(|| "none".into());
                        this.certificate.update(cx, |s, cx| {
                            *s = certificate_select(&certificate);
                            cx.notify();
                        });
                        cx.notify();
                    })
                    .ok();
                }
            })
            .detach();
        }
        Self {
            preview_deployment_id,
            domain_id,
            preview: None,
            restriction: None,
            host,
            path: form::input_state("/", window, cx),
            port: form::input_state("3000", window, cx),
            https: false,
            certificate: cx.new(|_| certificate_select("")),
            host_error: None,
            port_error: None,
            error: None,
            generating: false,
            pending: false,
            _sub: sub,
        }
    }

    fn generate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let app_name = self.preview.as_ref().map(|p| p.app_name.clone()).unwrap_or_default();
        let server_id = self.preview.as_ref().and_then(|p| p.application.as_ref()).and_then(|a| a.server_id.clone());
        self.generating = true;
        cx.notify();
        let request = api::call(cx, move |c| async move {
            domain::generate_domain(&c, &app_name, server_id.as_deref()).await
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.generating = false;
                match result {
                    Ok(host) => form::set_input(&this.host, host, window, cx),
                    Err(err) => {
                        sonner::error(format!("{err:#}"), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let host = self.host.read(cx).value().to_string();
        let path = form::input_value(&self.path, cx);
        let port = form::input_value(&self.port, cx);
        self.host_error = if host.is_empty() {
            Some("Add a hostname")
        } else if host != host.trim() {
            Some("Domain name cannot have leading or trailing spaces")
        } else {
            None
        };
        let port_number = port.parse::<i64>().ok();
        self.port_error = match port_number {
            _ if port.is_empty() => None,
            None => Some("Expected number"),
            Some(p) if p < 1 => Some("Port must be at least 1"),
            Some(p) if p > 65535 => Some("Port must be 65535 or below"),
            _ => None,
        };
        if self.host_error.is_some() || self.port_error.is_some() {
            cx.notify();
            return;
        }
        let mut input = Map::new();
        if let Some(id) = &self.domain_id {
            input.insert("domainId".into(), id.clone().into());
        }
        input.insert("previewDeploymentId".into(), self.preview_deployment_id.clone().into());
        input.insert("host".into(), host.trim().into());
        if !path.is_empty() {
            input.insert("path".into(), path.into());
        }
        if let Some(port) = port_number {
            input.insert("port".into(), port.into());
        }
        input.insert("https".into(), self.https.into());
        let certificate = self.certificate.read(cx).value().to_string();
        if !certificate.is_empty() {
            input.insert("certificateType".into(), certificate.into());
        }
        let input = Value::Object(input);
        let editing = self.domain_id.is_some();
        self.pending = true;
        self.error = None;
        cx.notify();
        let request = api::call(cx, move |c| async move {
            if editing { domain::update(&c, &input).await.map(drop) } else { domain::create(&c, &input).await.map(drop) }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success(if editing { "Domain Updated" } else { "Domain Created" }, None, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        this.error = Some(format!("{err:#}").into());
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
}

impl Render for AddPreviewDomain {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let traefik_me = self.host.read(cx).value().contains("sslip.io");
        let restriction = self.restriction.clone();
        let can_generate = matches!(restriction, Some(None));
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .when(traefik_me, |el| {
                el.child(alert_block(
                    AlertType::Info,
                    "Note: sslip.io is a public HTTP service and does not support SSL/HTTPS. HTTPS and certificate options will not have any effect.",
                ))
            })
            .child(
                form::item()
                    .child(form::label("Host"))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(div().flex_1().child(form::text_input(&self.host)))
                            .when(can_generate, |el| {
                                el.child(
                                    div()
                                        .id("generate-domain")
                                        .tooltip(|window, cx| Tooltip::new("Generate sslip.io domain").build(window, cx))
                                        .child(
                                            Button::new("generate-domain-button")
                                                .variant(Variant::Secondary)
                                                .loading(self.generating)
                                                .on_click(cx.listener(|this, _, window, cx| this.generate(window, cx)))
                                                .child(icon(Lucide::Dices).text_color(color::muted_foreground())),
                                        ),
                                )
                            }),
                    )
                    .when_some(restriction.flatten(), |el, r| {
                        el.child(form::description(format!(
                            "Allowed: {}{}",
                            r.patterns.join(", "),
                            if r.require_https { " (HTTPS required)" } else { "" }
                        )))
                    })
                    .when_some(self.host_error, |el, e| el.child(form::message(e))),
            )
            .child(form::text_field("Path", &self.path, None))
            .child(form::text_field("Container Port", &self.port, self.port_error))
            .child(
                form::switch_row(
                    "preview-domain-https",
                    "HTTPS",
                    "Automatically provision SSL Certificate.",
                    self.https,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.https = !this.https;
                        cx.notify();
                    }),
                )
                .mt_4(),
            )
            .when(self.https, |el| {
                el.child(form::item().child(form::label("Certificate Provider")).child(self.certificate.clone()))
            })
            .child(
                div().flex().justify_end().child(
                    Button::new("preview-domain-submit")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child(if self.domain_id.is_some() { "Update" } else { "Create" }),
                ),
            )
    }
}
