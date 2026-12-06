//! ≈ `components/dashboard/settings/dns/handle-dns-provider.tsx`: diálogo para engadir
//! ou editar un provedor DNS, con "Test Connection".
//!
//! Ao editar, `dnsProvider.one` trae os segredos enmascarados (`********`): se non se
//! tocan, o servidor mantén os gardados (`mergeDnsProviderConfig`).
//! O `<SelectItem>` de Dokploy leva a icona do provedor; o `Select` de gpui-kit só pinta texto.

use std::sync::LazyLock;

use dokploy_api::routers::dns_provider;
use dokploy_api::schema::dns_provider::{DnsProvider, DnsProviderConfig};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use regex::Regex;

use crate::components::dashboard::project::form::error_message;
use crate::components::dashboard::settings::servers::{OnChange, ui};
use crate::components::dashboard::shared::{form, select_field};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::sonner;
use crate::globals::color;
use crate::utils::api;

/// `providerLabels`
pub const PROVIDER_LABELS: [(&str, &str); 5] = [
    ("cloudflare", "Cloudflare"),
    ("route53", "AWS Route53"),
    ("porkbun", "Porkbun"),
    ("infomaniak", "Infomaniak"),
    ("ovh", "OVHcloud"),
];

/// `providerLabels[type] ?? type`
pub fn provider_label(provider_type: &str) -> &str {
    PROVIDER_LABELS
        .iter()
        .find(|(v, _)| *v == provider_type)
        .map_or(provider_type, |(_, l)| l)
}

/// `ovhEndpointLabels`
const OVH_ENDPOINT_LABELS: [(&str, &str); 7] = [
    ("ovh-eu", "OVHcloud Europe"),
    ("ovh-ca", "OVHcloud Canada"),
    ("ovh-us", "OVHcloud US"),
    ("kimsufi-eu", "Kimsufi Europe"),
    ("kimsufi-ca", "Kimsufi Canada"),
    ("soyoustart-eu", "So you Start Europe"),
    ("soyoustart-ca", "So you Start Canada"),
];

static VALID_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-zA-Z0-9_-]+$").expect("regex"));

/// `DnsProviderSchema.name`: o erro de zod, ou `None` se vale.
pub fn validate_name(name: &str) -> Option<&'static str> {
    if name.is_empty() {
        Some("Name is required")
    } else if !VALID_NAME.is_match(name) {
        Some("Only letters, numbers, dashes and underscores")
    } else {
        None
    }
}

/// Os valores do formulario (`DnsProviderForm`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormValues {
    pub name: String,
    pub provider_type: String,
    pub api_token: String,
    pub access_key_id: String,
    pub secret_access_key: String,
    pub api_key: String,
    pub secret_api_key: String,
    pub endpoint: String,
    pub application_key: String,
    pub application_secret: String,
    pub consumer_key: String,
    pub zone: String,
}

impl Default for FormValues {
    /// `defaultValues`
    fn default() -> Self {
        Self {
            name: String::new(),
            provider_type: "cloudflare".into(),
            api_token: String::new(),
            access_key_id: String::new(),
            secret_access_key: String::new(),
            api_key: String::new(),
            secret_api_key: String::new(),
            endpoint: "ovh-eu".into(),
            application_key: String::new(),
            application_secret: String::new(),
            consumer_key: String::new(),
            zone: String::new(),
        }
    }
}

impl FormValues {
    /// O `form.reset({...defaultValues, ...})` co provedor cargado.
    pub fn from_provider(provider: &DnsProvider) -> Self {
        let mut v = Self {
            name: provider.name.clone(),
            provider_type: provider.config.provider_type().into(),
            ..Self::default()
        };
        match provider.config.clone() {
            DnsProviderConfig::Cloudflare { api_token } | DnsProviderConfig::Infomaniak { api_token } => {
                v.api_token = api_token;
            }
            DnsProviderConfig::Route53 {
                access_key_id,
                secret_access_key,
            } => {
                v.access_key_id = access_key_id;
                v.secret_access_key = secret_access_key;
            }
            DnsProviderConfig::Porkbun { api_key, secret_api_key } => {
                v.api_key = api_key;
                v.secret_api_key = secret_api_key;
            }
            DnsProviderConfig::Ovh {
                endpoint,
                application_key,
                application_secret,
                consumer_key,
                zone,
            } => {
                v.endpoint = endpoint;
                v.application_key = application_key;
                v.application_secret = application_secret;
                v.consumer_key = consumer_key;
                v.zone = zone.unwrap_or_default();
            }
        }
        v
    }

    /// `buildConfig(data)`
    pub fn build_config(&self) -> DnsProviderConfig {
        match self.provider_type.as_str() {
            "route53" => DnsProviderConfig::Route53 {
                access_key_id: self.access_key_id.clone(),
                secret_access_key: self.secret_access_key.clone(),
            },
            "porkbun" => DnsProviderConfig::Porkbun {
                api_key: self.api_key.clone(),
                secret_api_key: self.secret_api_key.clone(),
            },
            "infomaniak" => DnsProviderConfig::Infomaniak {
                api_token: self.api_token.clone(),
            },
            "ovh" => DnsProviderConfig::Ovh {
                endpoint: self.endpoint.clone(),
                application_key: self.application_key.clone(),
                application_secret: self.application_secret.clone(),
                consumer_key: self.consumer_key.clone(),
                zone: Some(self.zone.trim().to_string()).filter(|z| !z.is_empty()),
            },
            _ => DnsProviderConfig::Cloudflare {
                api_token: self.api_token.clone(),
            },
        }
    }
}

/// `extractErrorMessage`: se a mensaxe é a lista de issues de zod en JSON, xunta os seus
/// `message`; senón, a mensaxe tal cal.
pub fn extract_error_message(message: &str) -> String {
    if let Ok(serde_json::Value::Array(issues)) = serde_json::from_str::<serde_json::Value>(message) {
        return issues
            .iter()
            .filter_map(|i| i.get("message").and_then(serde_json::Value::as_str))
            .filter(|m| !m.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
    }
    message.to_string()
}

/// Abre o diálogo. `dns_provider_id = None` engade un provedor.
pub fn open(dns_provider_id: Option<String>, on_saved: OnChange, window: &mut Window, cx: &mut App) {
    let editing = dns_provider_id.is_some();
    let view = cx.new(|cx| HandleDnsProvider::new(dns_provider_id, on_saved, window, cx));
    // Radix enfoca o primeiro campo ao abrir o diálogo.
    let name = view.read(cx).name.clone();
    window.defer(cx, move |window, cx| name.update(cx, |s, cx| s.focus(window, cx)));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(512.))
            .title(ui::dialog_header(
                if editing { "Update DNS Provider" } else { "Add DNS Provider" },
                Some(
                    "Connect a DNS provider to create records for your domains automatically instead of setting them up by hand.",
                ),
            ))
            .child(view.clone())
    });
}

pub struct HandleDnsProvider {
    dns_provider_id: Option<String>,
    name: Entity<InputState>,
    provider_type: Entity<select_field::State>,
    api_token: Entity<InputState>,
    access_key_id: Entity<InputState>,
    secret_access_key: Entity<InputState>,
    api_key: Entity<InputState>,
    secret_api_key: Entity<InputState>,
    endpoint: Entity<select_field::State>,
    application_key: Entity<InputState>,
    application_secret: Entity<InputState>,
    consumer_key: Entity<InputState>,
    zone: Entity<InputState>,
    name_error: Option<&'static str>,
    /// `isError && error.message` da mutation (create/update).
    error: Option<SharedString>,
    pending: bool,
    testing: bool,
    on_saved: OnChange,
    _subs: Vec<Subscription>,
}

impl HandleDnsProvider {
    fn new(dns_provider_id: Option<String>, on_saved: OnChange, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text = |placeholder: &str, window: &mut Window, cx: &mut Context<Self>| {
            let placeholder = SharedString::from(placeholder.to_string());
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let secret = |window: &mut Window, cx: &mut Context<Self>| cx.new(|cx| InputState::new(window, cx).masked(true));
        let defaults = FormValues::default();
        let name = text("prod-cloudflare", window, cx);
        let provider_type = select_field::state(&defaults.provider_type, PROVIDER_LABELS, window, cx);
        let endpoint = select_field::state(&defaults.endpoint, OVH_ENDPOINT_LABELS, window, cx);
        let subs = vec![
            // `form.watch("providerType")`
            cx.subscribe(&provider_type, |_, _, _: &select_field::Event, cx| cx.notify()),
            cx.subscribe(&name, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];

        if let Some(id) = dns_provider_id.clone() {
            let request = api::call(cx, move |c| async move { dns_provider::one(&c, &id).await });
            cx.spawn_in(window, async move |this, cx| {
                if let Ok(provider) = request.await {
                    this.update_in(cx, |this, window, cx| {
                        this.reset(&FormValues::from_provider(&provider), window, cx);
                        cx.notify();
                    })
                    .ok();
                }
            })
            .detach();
        }

        Self {
            dns_provider_id,
            name,
            provider_type,
            api_token: secret(window, cx),
            access_key_id: text("", window, cx),
            secret_access_key: secret(window, cx),
            api_key: text("", window, cx),
            secret_api_key: secret(window, cx),
            endpoint,
            application_key: text("", window, cx),
            application_secret: secret(window, cx),
            consumer_key: secret(window, cx),
            zone: text("example.com", window, cx),
            name_error: None,
            error: None,
            pending: false,
            testing: false,
            on_saved,
            _subs: subs,
        }
    }

    /// `form.reset(values)`
    fn reset(&mut self, v: &FormValues, window: &mut Window, cx: &mut Context<Self>) {
        let set = |state: &Entity<InputState>, value: &str, window: &mut Window, cx: &mut Context<Self>| {
            let value = value.to_string();
            state.update(cx, |s, cx| s.set_value(value, window, cx));
        };
        set(&self.name, &v.name, window, cx);
        select_field::set_value(&self.provider_type, &v.provider_type, window, cx);
        set(&self.api_token, &v.api_token, window, cx);
        set(&self.access_key_id, &v.access_key_id, window, cx);
        set(&self.secret_access_key, &v.secret_access_key, window, cx);
        set(&self.api_key, &v.api_key, window, cx);
        set(&self.secret_api_key, &v.secret_api_key, window, cx);
        select_field::set_value(&self.endpoint, &v.endpoint, window, cx);
        set(&self.application_key, &v.application_key, window, cx);
        set(&self.application_secret, &v.application_secret, window, cx);
        set(&self.consumer_key, &v.consumer_key, window, cx);
        set(&self.zone, &v.zone, window, cx);
    }

    fn values(&self, cx: &App) -> FormValues {
        let provider_type = Some(select_field::value(&self.provider_type, cx))
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "cloudflare".into());
        let endpoint = Some(select_field::value(&self.endpoint, cx))
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "ovh-eu".into());
        FormValues {
            name: form::value(&self.name, cx),
            provider_type,
            api_token: form::value(&self.api_token, cx),
            access_key_id: form::value(&self.access_key_id, cx),
            secret_access_key: form::value(&self.secret_access_key, cx),
            api_key: form::value(&self.api_key, cx),
            secret_api_key: form::value(&self.secret_api_key, cx),
            endpoint,
            application_key: form::value(&self.application_key, cx),
            application_secret: form::value(&self.application_secret, cx),
            consumer_key: form::value(&self.consumer_key, cx),
            zone: form::value(&self.zone, cx),
        }
    }

    /// `form.trigger()`: só o nome ten regras no esquema do cliente.
    fn validate(&mut self, cx: &mut Context<Self>) -> Option<FormValues> {
        let values = self.values(cx);
        self.name_error = validate_name(&values.name);
        cx.notify();
        self.name_error.is_none().then_some(values)
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let Some(values) = self.validate(cx) else { return };
        self.pending = true;
        self.error = None;
        let id = self.dns_provider_id.clone();
        let editing = id.is_some();
        let config = values.build_config();
        let request = api::call(cx, move |c| async move {
            match id {
                Some(id) => dns_provider::update(&c, &id, &values.name, &config).await,
                None => dns_provider::create(&c, &values.name, &config).await,
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success(
                            if editing { "DNS provider updated" } else { "DNS provider created" },
                            None,
                            cx,
                        );
                        (this.on_saved)(window, cx);
                        window.close_dialog(cx);
                    }
                    // `.catch(() => {})`: só o `AlertBlock` co erro.
                    Err(err) => this.error = Some(error_message(&err).into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn test_connection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.testing {
            return;
        }
        let Some(values) = self.validate(cx) else { return };
        self.testing = true;
        let id = self.dns_provider_id.clone();
        let config = values.build_config();
        let request = api::call(cx, move |c| async move {
            dns_provider::test_connection(&c, id.as_deref(), Some(&config)).await
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, _, cx| {
                this.testing = false;
                match result {
                    Ok(()) => {
                        sonner::success("Connection successful", None, cx);
                    }
                    Err(err) => {
                        let description = extract_error_message(&error_message(&err));
                        sonner::error_with("Connection failed", Some(description.into()), cx);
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

/// `FormField` cun `Input` e descrición opcional.
fn field(title: &'static str, state: &Entity<InputState>, desc: Option<&'static str>) -> Div {
    form::item(form::label(title), form::input(state), desc, None)
}

impl Render for HandleDnsProvider {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let provider_type = select_field::value(&self.provider_type, cx);
        let editing = self.dns_provider_id.is_some();

        let provider_fields: Vec<AnyElement> = match provider_type.as_str() {
            "route53" => vec![
                field("Access Key ID", &self.access_key_id, None).into_any_element(),
                field(
                    "Secret Access Key",
                    &self.secret_access_key,
                    Some(
                        "Use an IAM user/role scoped to route53:ListHostedZones, route53:ListResourceRecordSets and route53:ChangeResourceRecordSets — avoid root account credentials.",
                    ),
                )
                .into_any_element(),
            ],
            "porkbun" => vec![
                field("API Key", &self.api_key, None).into_any_element(),
                field(
                    "Secret API Key",
                    &self.secret_api_key,
                    Some(
                        "Create API keys at porkbun.com/account/api and make sure API access is enabled for the domains you want Dokploy to manage.",
                    ),
                )
                .into_any_element(),
            ],
            "infomaniak" => vec![
                field(
                    "API Token",
                    &self.api_token,
                    Some(
                        "Create a token at manager.infomaniak.com with the domain:read, dns:read and dns:write scopes.",
                    ),
                )
                .into_any_element(),
            ],
            "ovh" => {
                // `<br />` entre os cinco permisos.
                let rights = div()
                    .flex()
                    .flex_col()
                    .text_sm()
                    .text_color(color::muted_foreground())
                    .child("Create the three keys at once on api.ovh.com/createToken, with exactly these five rights:")
                    .children(
                        [
                            "GET /domain/zone",
                            "GET /domain/zone/*",
                            "POST /domain/zone/*",
                            "PUT /domain/zone/*",
                            "DELETE /domain/zone/*",
                        ]
                        .map(|r| div().font_family("monospace").child(r)),
                    )
                    .child(
                        "The first one lists your zones and has to be granted on its own: OVH matches rights per exact path, so /domain/zone/* does not cover it.",
                    );
                vec![
                    form::item(
                        form::label("API Endpoint"),
                        select_field::select(&self.endpoint, "Select an endpoint"),
                        None,
                        None,
                    )
                    .into_any_element(),
                    field("Application Key", &self.application_key, None).into_any_element(),
                    field("Application Secret", &self.application_secret, None).into_any_element(),
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(form::label("Consumer Key"))
                        .child(form::input(&self.consumer_key))
                        .child(rights)
                        .into_any_element(),
                    field(
                        "Zone (optional)",
                        &self.zone,
                        Some(
                            "Restrict this provider to a single DNS zone: Dokploy will only list and change records in it. Leave empty to use every zone the credentials can access. When set, the GET /domain/zone right is not needed. This is enforced by Dokploy only, so also limit the OVH token to that zone if you need a hard guarantee.",
                        ),
                    )
                    .into_any_element(),
                ]
            }
            _ => vec![
                field(
                    "API Token",
                    &self.api_token,
                    Some(
                        "Create a token scoped to Zone → DNS → Edit for the zones you want Dokploy to manage. Avoid the Global API Key.",
                    ),
                )
                .into_any_element(),
            ],
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(form::item(
                form::label("Name"),
                form::input(&self.name),
                None,
                self.name_error.map(SharedString::from),
            ))
            .child(form::item(
                form::label("Provider"),
                select_field::select(&self.provider_type, "Select a provider").disabled(editing),
                None,
                None,
            ))
            .children(provider_fields)
            // `DialogFooter className="flex w-full flex-row justify-between gap-2"`
            .child(
                div()
                    .flex()
                    .w_full()
                    .justify_between()
                    .gap_2()
                    .child(
                        Button::new("test-dns-provider")
                            .variant(Variant::Secondary)
                            .loading(self.testing)
                            .on_click(cx.listener(|this, _, window, cx| this.test_connection(window, cx)))
                            .child("Test Connection"),
                    )
                    .child(
                        Button::new("submit-dns-provider")
                            .loading(self.pending)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .child(if editing { "Update" } else { "Create" }),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use dokploy_api::schema::dns_provider::{DnsProvider, DnsProviderConfig};

    use super::{FormValues, extract_error_message, provider_label, validate_name};

    #[test]
    fn names_like_zod() {
        assert_eq!(validate_name("prod-cloudflare_1"), None);
        assert_eq!(validate_name(""), Some("Name is required"));
        assert_eq!(validate_name("prod cloudflare"), Some("Only letters, numbers, dashes and underscores"));
        assert_eq!(validate_name("prod.cf"), Some("Only letters, numbers, dashes and underscores"));
    }

    #[test]
    fn build_config_per_provider() {
        let mut v = FormValues {
            name: "x".into(),
            api_token: "tok".into(),
            ..FormValues::default()
        };
        assert_eq!(v.build_config(), DnsProviderConfig::Cloudflare { api_token: "tok".into() });
        v.provider_type = "infomaniak".into();
        assert_eq!(v.build_config(), DnsProviderConfig::Infomaniak { api_token: "tok".into() });
        v.provider_type = "ovh".into();
        v.zone = "  ".into();
        let DnsProviderConfig::Ovh { zone, endpoint, .. } = v.build_config() else { panic!() };
        assert_eq!((zone, endpoint.as_str()), (None, "ovh-eu"));
        v.zone = " example.com ".into();
        let DnsProviderConfig::Ovh { zone, .. } = v.build_config() else { panic!() };
        assert_eq!(zone.as_deref(), Some("example.com"));
    }

    #[test]
    fn form_from_provider_round_trips() {
        let config = DnsProviderConfig::Porkbun {
            api_key: "pk".into(),
            secret_api_key: "********".into(),
        };
        let provider = DnsProvider {
            dns_provider_id: "d1".into(),
            name: "pb".into(),
            provider_type: "porkbun".into(),
            config: config.clone(),
            created_at: None,
        };
        let v = FormValues::from_provider(&provider);
        assert_eq!(v.provider_type, "porkbun");
        assert_eq!(v.endpoint, "ovh-eu");
        assert_eq!(v.build_config(), config);
    }

    #[test]
    fn error_messages() {
        assert_eq!(extract_error_message("Invalid token"), "Invalid token");
        assert_eq!(
            extract_error_message(r#"[{"message":"Required"},{"message":""},{"message":"Too short"}]"#),
            "Required, Too short"
        );
        assert_eq!(provider_label("route53"), "AWS Route53");
        assert_eq!(provider_label("other"), "other");
    }
}
