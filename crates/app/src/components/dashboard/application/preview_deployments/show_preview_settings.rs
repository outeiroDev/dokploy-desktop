//! ≈ `components/dashboard/application/preview-deployments/show-preview-settings.tsx`:
//! diálogo "Preview Deployment Settings" (dominio comodín, porto, etiquetas, límite,
//! HTTPS, activar, SSO, permisos de colaborador e variables).

use dokploy_api::routers::application;
use dokploy_api::routers::proprietary::forward_auth;
use dokploy_api::schema::application::Application;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::json;

use crate::components::dashboard::application::application_query::{self, ApplicationQuery};
use crate::components::dashboard::application::environment::secrets::{self, Secrets};
use crate::components::dashboard::application::form::{self, ListInput};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::select::{Select, SelectEvent};
use crate::components::ui::sonner;
use crate::globals::color;
use crate::utils::{api, session};

pub struct ShowPreviewSettings {
    application_id: String,
    query: Entity<ApplicationQuery>,
    wildcard: Entity<InputState>,
    path: Entity<InputState>,
    port: Entity<InputState>,
    labels: Entity<ListInput>,
    limit: Entity<InputState>,
    https: bool,
    certificate: Entity<Select>,
    custom_resolver: Entity<InputState>,
    require_collaborator: bool,
    env: Entity<Secrets>,
    build_args: Entity<Secrets>,
    build_secrets: Entity<Secrets>,
    errors: Vec<(&'static str, &'static str)>,
    pending: bool,
    setting_sso: bool,
    _subs: Vec<Subscription>,
}

pub fn open(application_id: String, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| ShowPreviewSettings::new(application_id, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w(px(1024.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Preview Deployment Settings"))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child("Adjust the settings for preview deployments of this application, including environment variables, build options, and deployment rules."),
                    ),
            )
            .child(
                div()
                    .id("preview-settings-scroll")
                    .max_h(window.viewport_size().height * 0.75)
                    .overflow_y_scroll()
                    .pr_2()
                    .child(view.clone()),
            )
    });
}

fn certificate_select(value: String) -> Select {
    Select::new(value, 470.)
        .placeholder("Select a certificate provider")
        .options([("none", "None"), ("letsencrypt", "Let's Encrypt"), ("custom", "Custom Resolver")])
}

impl ShowPreviewSettings {
    fn new(application_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = application_query::get(&application_id, cx);
        let wildcard = form::input_state("*.sslip.io", window, cx);
        let certificate = cx.new(|_| certificate_select("none".into()));
        let env = cx.new(|cx| Secrets::new("preview-env", "NODE_ENV=production\nPORT=3000", window, cx));
        let build_args = cx.new(|cx| Secrets::new("preview-build-args", "NPM_TOKEN=xyz", window, cx));
        let build_secrets = cx.new(|cx| Secrets::new("preview-build-secrets", "NPM_TOKEN=xyz", window, cx));
        let subs = vec![
            cx.subscribe(&wildcard, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.subscribe(&certificate, |_, _, _: &SelectEvent, cx| cx.notify()),
            cx.observe(&env, |_, _, cx| cx.notify()),
            cx.observe(&build_args, |_, _, cx| cx.notify()),
            cx.observe(&build_secrets, |_, _, cx| cx.notify()),
            cx.observe(&query, |_, _, cx| cx.notify()),
        ];
        let mut this = Self {
            application_id,
            query: query.clone(),
            wildcard,
            path: form::input_state("/", window, cx),
            port: form::input_state("3000", window, cx),
            labels: cx.new(|cx| {
                ListInput::new("preview-labels", "Enter a label (e.g. enhancements, needs-review)", true, window, cx)
            }),
            limit: form::input_state("3000", window, cx),
            https: false,
            certificate,
            custom_resolver: form::input_state("my-custom-resolver", window, cx),
            require_collaborator: true,
            env,
            build_args,
            build_secrets,
            errors: Vec::new(),
            pending: false,
            setting_sso: false,
            _subs: subs,
        };
        if let Some(app) = query.read(cx).data().cloned() {
            this.reset(&app, window, cx);
        }
        this
    }

    fn reset(&mut self, app: &Application, window: &mut Window, cx: &mut Context<Self>) {
        let text = |v: &Option<String>, default: &str| v.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| default.into());
        self.env.update(cx, |s, cx| s.set_value(app.preview_env.clone().unwrap_or_default(), window, cx));
        self.build_args
            .update(cx, |s, cx| s.set_value(app.preview_build_args.clone().unwrap_or_default(), window, cx));
        self.build_secrets
            .update(cx, |s, cx| s.set_value(app.preview_build_secrets.clone().unwrap_or_default(), window, cx));
        form::set_input(&self.wildcard, text(&app.preview_wildcard, "*.sslip.io"), window, cx);
        form::set_input(&self.port, app.preview_port.unwrap_or(3000).to_string(), window, cx);
        let labels = app.preview_labels.clone().unwrap_or_default();
        self.labels.update(cx, |l, cx| l.set_items(labels, cx));
        form::set_input(&self.limit, app.preview_limit.unwrap_or(3).to_string(), window, cx);
        self.https = app.preview_https.unwrap_or(false);
        form::set_input(&self.path, text(&app.preview_path, "/"), window, cx);
        let certificate = text(&app.preview_certificate_type, "none");
        self.certificate.update(cx, |s, cx| {
            *s = certificate_select(certificate);
            cx.notify();
        });
        form::set_input(&self.custom_resolver, app.preview_custom_cert_resolver.clone().unwrap_or_default(), window, cx);
        self.require_collaborator = app.preview_require_collaborator_permissions.unwrap_or(true);
        cx.notify();
    }

    fn update(&mut self, input: serde_json::Value, ok: &'static str, cx: &mut Context<Self>) {
        let request = api::call(cx, move |c| async move { application::update(&c, &input).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        application_query::refetch(&this.query, cx);
                        sonner::success(ok, None, cx);
                    }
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

    fn set_sso(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.setting_sso = true;
        cx.notify();
        let id = self.application_id.clone();
        let request = api::call(cx, move |c| async move { forward_auth::set_preview_enabled(&c, &id, enabled).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.setting_sso = false;
                match result {
                    Ok(()) => {
                        application_query::refetch(&this.query, cx);
                        sonner::success(
                            if enabled {
                                "SSO enabled for preview deployments"
                            } else {
                                "SSO disabled for preview deployments"
                            },
                            None,
                            cx,
                        );
                    }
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

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let number = |s: &Entity<InputState>| form::input_value(s, cx).parse::<i64>().ok();
        let certificate = self.certificate.read(cx).value().to_string();
        let resolver = form::input_value(&self.custom_resolver, cx);
        let mut errors = Vec::new();
        if number(&self.port).is_none() {
            errors.push(("port", "Expected number"));
        }
        if number(&self.limit).is_none() {
            errors.push(("previewLimit", "Expected number"));
        }
        if certificate == "custom" && resolver.is_empty() {
            errors.push(("previewCustomCertResolver", "Required"));
        }
        self.errors = errors;
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }
        let input = json!({
            "previewEnv": self.env.read(cx).value(cx),
            "previewBuildArgs": self.build_args.read(cx).value(cx),
            "previewBuildSecrets": self.build_secrets.read(cx).value(cx),
            "previewWildcard": self.wildcard.read(cx).value().to_string(),
            "previewPort": number(&self.port),
            "previewLabels": self.labels.read(cx).items(),
            "applicationId": self.application_id,
            "previewLimit": number(&self.limit),
            "previewHttps": self.https,
            "previewPath": self.path.read(cx).value().to_string(),
            "previewCertificateType": certificate,
            "previewCustomCertResolver": resolver,
            "previewRequireCollaboratorPermissions": self.require_collaborator,
        });
        self.pending = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { application::update(&c, &input).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Preview Deployments settings updated", None, cx);
                        application_query::refetch(&this.query, cx);
                    }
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

    fn error(&self, field: &str) -> Option<&'static str> {
        self.errors.iter().find(|(f, _)| *f == field).map(|(_, m)| *m)
    }
}

impl Render for ShowPreviewSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let data = self.query.read(cx).data().cloned().unwrap_or_default();
        let have_license = session::session(cx).read(cx).have_valid_license;
        let enabled = data.is_preview_deployments_active.unwrap_or(false);
        let sso = data.preview_forward_auth_enabled.unwrap_or(false);
        let traefik_me = self.wildcard.read(cx).value().contains("sslip.io");
        let certificate = self.certificate.read(cx).value().to_string();
        let dockerfile = data.is_dockerfile();
        let pair = |a: Div, b: Div| div().flex().gap_4().child(a.flex_1()).child(b.flex_1());

        let env = self.env.update(cx, |s, cx| {
            s.render_with(
                "Environment Settings",
                div().child("You can add environment variables to your resource.").into_any_element(),
                cx,
            )
        });
        let build = dockerfile.then(|| {
            (
                self.build_args.update(cx, |s, cx| {
                    s.render_with(
                        "Build-time Arguments",
                        secrets::docs_description(
                            "Arguments are available only at build-time. See documentation",
                            "https://docs.docker.com/build/building/variables/",
                        ),
                        cx,
                    )
                }),
                self.build_secrets.update(cx, |s, cx| {
                    s.render_with(
                        "Build-time Secrets",
                        secrets::docs_description(
                            "Secrets are specially designed for sensitive information and are only available at build-time. See documentation",
                            "https://docs.docker.com/build/building/secrets/",
                        ),
                        cx,
                    )
                }),
            )
        });

        div()
            .flex()
            .flex_col()
            .gap_4()
            .when(traefik_me, |el| {
                el.child(alert_block(
                    AlertType::Info,
                    "Note: sslip.io is a public HTTP service and does not support SSL/HTTPS. HTTPS and certificate options will not have any effect.",
                ))
            })
            .child(pair(
                form::text_field("Wildcard Domain", &self.wildcard, None),
                form::text_field("Preview Path", &self.path, None),
            ))
            .child(pair(form::text_field("Port", &self.port, self.error("port")), div()))
            .child(
                form::item()
                    .child(div().flex().items_center().gap_2().child(form::label("Preview Labels")).child(form::help(
                        "preview-labels-help",
                        "Add a labels that will trigger a preview deployment for a pull request. If no labels are specified, all pull requests will trigger a preview deployment.",
                    )))
                    .child(self.labels.clone()),
            )
            .child(pair(
                form::text_field("Preview Limit", &self.limit, self.error("previewLimit")),
                form::switch_row(
                    "preview-https",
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
            ))
            .when(self.https || certificate == "custom", |el| {
                el.child(
                    pair(
                        if self.https {
                            form::item().child(form::label("Certificate Provider")).child(self.certificate.clone())
                        } else {
                            div()
                        },
                        if certificate == "custom" {
                            form::text_field(
                                "Certificate Provider",
                                &self.custom_resolver,
                                self.error("previewCustomCertResolver"),
                            )
                        } else {
                            div()
                        },
                    ),
                )
            })
            .child(form::switch_card(
                "preview-enabled",
                "Enable preview deployments",
                "Enable or disable preview deployments for this application.",
                enabled,
                false,
                cx.listener(move |this, _, _, cx| {
                    let input = json!({ "isPreviewDeploymentsActive": !enabled, "applicationId": this.application_id });
                    this.update(
                        input,
                        if !enabled { "Preview deployments enabled" } else { "Preview deployments disabled" },
                        cx,
                    );
                }),
            ))
            .when(have_license || sso, |el| {
                el.child(form::switch_card(
                    "preview-sso",
                    "Protect previews with SSO",
                    "Require visitors to log in through your identity provider.",
                    sso,
                    self.setting_sso,
                    cx.listener(move |this, _, _, cx| this.set_sso(!sso, cx)),
                ))
            })
            .child(
                form::switch_row(
                    "preview-collaborators",
                    "Require Collaborator Permissions",
                    div()
                        .child("Require collaborator permissions to preview deployments, valid roles are:")
                        .child(div().child("Admin"))
                        .child(div().child("Maintain"))
                        .child(div().child("Write")),
                    self.require_collaborator,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.require_collaborator = !this.require_collaborator;
                        cx.notify();
                    }),
                )
                .mt_4(),
            )
            .child(env)
            .when_some(build, |el, (args, secrets_el)| el.child(args).child(secrets_el))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .pt_2()
                    .child(
                        Button::new("preview-settings-cancel")
                            .variant(Variant::Secondary)
                            .on_click(|_, window, cx| window.close_dialog(cx))
                            .child("Cancel"),
                    )
                    .child(
                        Button::new("preview-settings-save")
                            .loading(self.pending)
                            .on_click(cx.listener(|this, _, _, cx| this.submit(cx)))
                            .child("Save"),
                    ),
            )
    }
}
