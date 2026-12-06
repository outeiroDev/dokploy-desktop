//! ≈ `components/dashboard/settings/vault/handle-vault-provider.tsx`: diálogo para engadir
//! ou editar un provedor de segredos (HashiCorp, Infisical, AWS, Doppler, Azure,
//! Scaleway, Phase) e os proxectos/ambientes que o poden usar.
//!
//! O formulario é plano coma o de Dokploy (`VaultProviderSchema`): un campo por chave e
//! `build_config` monta a `config` do `providerType` escollido.
//! Diferenza: os `SelectItem` do provedor non levan a icona (o `Select` só pinta texto).

use std::collections::HashMap;
use std::sync::LazyLock;

use dokploy_api::routers::{project, vault_provider};
use dokploy_api::schema::Project;
use dokploy_api::schema::vault_provider::{VaultProvider, VaultProviderAssignment, VaultProviderInput};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use regex::Regex;
use serde_json::{Map, Value};

use crate::components::dashboard::application::advanced::form::error_message;
use crate::components::dashboard::application::form;
use crate::components::dashboard::settings::servers::{OnChange, ui};
use crate::components::dashboard::shared::select_field::{self, State as SelectState};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::api;

/// `providerLabels` deste diálogo (o da lista di só "HashiCorp Vault").
pub const PROVIDER_LABELS: [(&str, &str); 8] = [
    ("hashicorp", "HashiCorp Vault / OpenBao"),
    ("infisical", "Infisical"),
    ("aws", "AWS Secrets Manager"),
    ("aws-parameter-store", "AWS Parameter Store"),
    ("doppler", "Doppler"),
    ("azure", "Azure Key Vault"),
    ("scaleway", "Scaleway Secret Manager"),
    ("phase", "Phase"),
];

/// `defaultValues` dos campos de texto (todos `z.string()`).
const DEFAULTS: [(&str, &str); 32] = [
    ("name", ""),
    ("url", ""),
    ("token", ""),
    ("namespace", ""),
    ("mount", "secret"),
    ("siteUrl", "https://app.infisical.com"),
    ("clientId", ""),
    ("clientSecret", ""),
    ("projectId", ""),
    ("environmentSlug", ""),
    ("secretPath", "/"),
    ("region", ""),
    ("accessKeyId", ""),
    ("secretAccessKey", ""),
    ("parameterPath", ""),
    ("serviceToken", ""),
    ("awsEndpoint", ""),
    ("vaultUri", ""),
    ("tenantId", ""),
    ("azureClientId", ""),
    ("azureClientSecret", ""),
    ("dopplerProject", ""),
    ("dopplerConfig", ""),
    ("scalewayRegion", "fr-par"),
    ("scalewayProjectId", ""),
    ("scalewaySecretKey", ""),
    ("scalewayApiUrl", "https://api.scaleway.com"),
    ("phaseToken", ""),
    ("phaseAppId", ""),
    ("phaseEnv", ""),
    ("phasePath", "/"),
    ("phaseApiUrl", "https://api.phase.dev"),
];

/// Campos con `<Input type="password">`.
const PASSWORDS: [&str; 7] = [
    "token",
    "clientSecret",
    "secretAccessKey",
    "serviceToken",
    "azureClientSecret",
    "scalewaySecretKey",
    "phaseToken",
];

/// O que `maskVaultProviderConfig` pon nos segredos gardados.
const MASK: &str = "********";

static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-zA-Z0-9_-]+$").expect("regex"));
static SCHEME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-zA-Z][a-zA-Z0-9+.-]*:(.*)$").expect("regex"));

/// `new URL(value)` sen erro: esquema e algo despois; `http(s)` precisan host.
pub fn is_valid_url(value: &str) -> bool {
    let value = value.trim();
    let Some(caps) = SCHEME.captures(value) else { return false };
    let rest = &caps[1];
    let scheme = value[..value.len() - rest.len() - 1].to_ascii_lowercase();
    if matches!(scheme.as_str(), "http" | "https" | "ws" | "wss" | "ftp") {
        let host = rest.trim_start_matches(['/', '\\']);
        let host = host.split(['/', '?', '#']).next().unwrap_or("");
        let host = host.rsplit('@').next().unwrap_or("");
        // `[::1]:8200` ou `host:port`
        let (name, port) = match host.find(']') {
            Some(end) if host.starts_with('[') => (&host[..=end], host[end + 1..].strip_prefix(':')),
            _ => match host.rsplit_once(':') {
                Some((h, p)) => (h, Some(p)),
                None => (host, None),
            },
        };
        return !name.is_empty()
            && !name.contains(' ')
            && port.is_none_or(|p| p.is_empty() || p.parse::<u16>().is_ok());
    }
    // Outros esquemas (`foo:bar`) tamén os acepta `new URL`.
    true
}

/// Os valores do formulario: `providerType` e os campos de texto por nome.
#[derive(Debug, Clone, PartialEq)]
pub struct VaultForm {
    pub provider_type: String,
    pub fields: HashMap<&'static str, String>,
}

impl Default for VaultForm {
    fn default() -> Self {
        Self {
            provider_type: "hashicorp".into(),
            fields: DEFAULTS.iter().map(|(k, v)| (*k, v.to_string())).collect(),
        }
    }
}

impl VaultForm {
    pub fn get(&self, key: &str) -> &str {
        self.fields.get(key).map(String::as_str).unwrap_or("")
    }

    fn set(&mut self, key: &'static str, value: Option<&Value>) {
        let value = value.and_then(Value::as_str).unwrap_or("").to_string();
        self.fields.insert(key, value);
    }

    /// O `useEffect` que fai `form.reset` co provedor gardado.
    pub fn from_provider(provider: &VaultProvider) -> Self {
        let mut form = Self::default();
        let config = &provider.config;
        let c = |k: &str| config.get(k);
        form.fields.insert("name", provider.name.clone());
        form.provider_type = c("providerType")
            .and_then(Value::as_str)
            .unwrap_or(&provider.provider_type)
            .to_string();
        match form.provider_type.as_str() {
            "hashicorp" => {
                form.set("url", c("url"));
                form.set("token", c("token"));
                form.set("namespace", c("namespace"));
                form.set("mount", c("mount"));
            }
            "infisical" => {
                for k in ["siteUrl", "clientId", "clientSecret", "projectId", "environmentSlug", "secretPath"] {
                    form.set(k, c(k));
                }
            }
            "aws" | "aws-parameter-store" => {
                form.set("region", c("region"));
                form.set("accessKeyId", c("accessKeyId"));
                form.set("secretAccessKey", c("secretAccessKey"));
                form.set("awsEndpoint", c("endpoint"));
                if form.provider_type == "aws-parameter-store" {
                    form.set("parameterPath", c("parameterPath"));
                }
            }
            "doppler" => {
                form.set("serviceToken", c("serviceToken"));
                form.set("dopplerProject", c("project"));
                form.set("dopplerConfig", c("config"));
            }
            "azure" => {
                form.set("vaultUri", c("vaultUri"));
                form.set("tenantId", c("tenantId"));
                form.set("azureClientId", c("clientId"));
                form.set("azureClientSecret", c("clientSecret"));
            }
            "scaleway" => {
                form.set("scalewayRegion", c("region"));
                form.set("scalewayProjectId", c("projectId"));
                form.set("scalewaySecretKey", c("secretKey"));
                form.set("scalewayApiUrl", c("apiUrl"));
            }
            "phase" => {
                form.set("phaseToken", c("token"));
                form.set("phaseAppId", c("appId"));
                form.set("phaseEnv", c("env"));
                form.set("phasePath", c("path"));
                form.set("phaseApiUrl", c("apiUrl"));
            }
            _ => {}
        }
        form
    }

    /// `VaultProviderSchema` (`superRefine` incluído): o primeiro erro de cada campo.
    pub fn validate(&self) -> HashMap<&'static str, &'static str> {
        let mut errors: HashMap<&'static str, &'static str> = HashMap::new();
        let mut add = |field: &'static str, message: &'static str| {
            errors.entry(field).or_insert(message);
        };
        let name = self.get("name");
        if name.is_empty() {
            add("name", "Name is required");
        } else if !NAME.is_match(name) {
            add("name", "Only letters, numbers, dashes and underscores (used in ${{vault.<name>.<secret>}})");
        }
        let t = self.provider_type.as_str();
        let invalid_url = |field: &str| !self.get(field).is_empty() && !is_valid_url(self.get(field));
        if t == "hashicorp" && invalid_url("url") {
            add("url", "Enter a valid URL (e.g. https://vault.example.com:8200)");
        }
        if t == "azure" && invalid_url("vaultUri") {
            add("vaultUri", "Enter a valid URL (e.g. https://my-vault.vault.azure.net)");
        }
        if (t == "aws" || t == "aws-parameter-store") && invalid_url("awsEndpoint") {
            add("awsEndpoint", "Enter a valid URL");
        }
        let parameter_path = self.get("parameterPath");
        if t == "aws-parameter-store" && !parameter_path.is_empty() && !parameter_path.trim().starts_with('/') {
            add("parameterPath", "Parameter discovery path must start with /");
        }
        if t == "scaleway" && invalid_url("scalewayApiUrl") {
            add("scalewayApiUrl", "Enter a valid URL (e.g. https://api.scaleway.com)");
        }
        if t == "infisical" && invalid_url("siteUrl") {
            add("siteUrl", "Enter a valid URL (e.g. https://app.infisical.com)");
        }
        if t == "phase" && invalid_url("phaseApiUrl") {
            add("phaseApiUrl", "Enter a valid URL (e.g. https://api.phase.dev)");
        }

        let required: &[(&'static str, &'static str)] = match t {
            "hashicorp" => &[
                ("url", "Vault URL is required"),
                ("token", "Token is required"),
                ("mount", "Mount is required"),
            ],
            "infisical" => &[
                ("siteUrl", "Site URL is required"),
                ("clientId", "Client ID is required"),
                ("clientSecret", "Client Secret is required"),
                ("projectId", "Project ID is required"),
                ("environmentSlug", "Environment is required"),
            ],
            "aws" | "aws-parameter-store" => &[
                ("region", "Region is required"),
                ("accessKeyId", "Access Key ID is required"),
                ("secretAccessKey", "Secret Access Key is required"),
            ],
            "doppler" => &[("serviceToken", "Service Token is required")],
            "azure" => &[
                ("vaultUri", "Vault URI is required"),
                ("tenantId", "Tenant ID is required"),
                ("azureClientId", "Client ID is required"),
                ("azureClientSecret", "Client Secret is required"),
            ],
            "scaleway" => &[
                ("scalewayRegion", "Region is required"),
                ("scalewayProjectId", "Project ID is required"),
                ("scalewaySecretKey", "Secret Key is required"),
            ],
            "phase" => &[
                ("phaseToken", "Service Account REST API token is required"),
                ("phaseAppId", "App ID is required"),
                ("phaseEnv", "Environment is required"),
            ],
            _ => &[],
        };
        for (field, message) in required {
            if self.get(field).is_empty() {
                add(field, message);
            }
        }

        let token = self.get("serviceToken");
        if t == "doppler" && !token.is_empty() && !token.starts_with("dp.st.") && token != MASK {
            for field in ["dopplerProject", "dopplerConfig"] {
                if self.get(field).is_empty() {
                    add(field, "Required for personal/CLI tokens (dp.pt. / dp.ct.)");
                }
            }
        }
        errors
    }

    /// `buildConfig`: os `|| undefined` non se envían e os `|| "<x>"` levan o valor por defecto.
    pub fn build_config(&self) -> Value {
        let g = |k: &str| self.get(k).to_string();
        let or = |k: &str, default: &str| {
            let v = self.get(k);
            if v.is_empty() { default.to_string() } else { v.to_string() }
        };
        let mut config = Map::new();
        fn optional(config: &mut Map<String, Value>, k: &str, v: &str) {
            if !v.is_empty() {
                config.insert(k.into(), Value::String(v.to_string()));
            }
        }
        let put = |config: &mut Map<String, Value>, k: &str, v: String| {
            config.insert(k.into(), Value::String(v));
        };
        put(&mut config, "providerType", self.provider_type.clone());
        match self.provider_type.as_str() {
            "hashicorp" => {
                put(&mut config, "url", g("url"));
                put(&mut config, "token", g("token"));
                put(&mut config, "mount", or("mount", "secret"));
                optional(&mut config, "namespace", self.get("namespace"));
            }
            "infisical" => {
                put(&mut config, "siteUrl", or("siteUrl", "https://app.infisical.com"));
                put(&mut config, "clientId", g("clientId"));
                put(&mut config, "clientSecret", g("clientSecret"));
                put(&mut config, "projectId", g("projectId"));
                put(&mut config, "environmentSlug", g("environmentSlug"));
                put(&mut config, "secretPath", or("secretPath", "/"));
            }
            "aws" | "aws-parameter-store" => {
                put(&mut config, "region", g("region"));
                put(&mut config, "accessKeyId", g("accessKeyId"));
                put(&mut config, "secretAccessKey", g("secretAccessKey"));
                optional(&mut config, "endpoint", self.get("awsEndpoint"));
                if self.provider_type == "aws-parameter-store" {
                    optional(&mut config, "parameterPath", self.get("parameterPath").trim());
                }
            }
            "doppler" => {
                put(&mut config, "serviceToken", g("serviceToken"));
                optional(&mut config, "project", self.get("dopplerProject"));
                optional(&mut config, "config", self.get("dopplerConfig"));
            }
            "azure" => {
                put(&mut config, "vaultUri", g("vaultUri"));
                put(&mut config, "tenantId", g("tenantId"));
                put(&mut config, "clientId", g("azureClientId"));
                put(&mut config, "clientSecret", g("azureClientSecret"));
            }
            "scaleway" => {
                put(&mut config, "region", or("scalewayRegion", "fr-par"));
                put(&mut config, "projectId", g("scalewayProjectId"));
                put(&mut config, "secretKey", g("scalewaySecretKey"));
                put(&mut config, "apiUrl", or("scalewayApiUrl", "https://api.scaleway.com"));
            }
            "phase" => {
                put(&mut config, "token", g("phaseToken"));
                put(&mut config, "appId", g("phaseAppId"));
                put(&mut config, "env", g("phaseEnv"));
                put(&mut config, "path", or("phasePath", "/"));
                put(&mut config, "apiUrl", or("phaseApiUrl", "https://api.phase.dev"));
            }
            _ => {}
        }
        Value::Object(config)
    }
}

/// `toggleProject`
pub fn toggle_project(assignments: &mut Vec<VaultProviderAssignment>, project_id: &str) {
    if assignments.iter().any(|a| a.project_id == project_id) {
        assignments.retain(|a| a.project_id != project_id);
    } else {
        assignments.push(VaultProviderAssignment {
            project_id: project_id.to_string(),
            environment_ids: Vec::new(),
        });
    }
}

/// `toggleEnvironment`
pub fn toggle_environment(assignments: &mut [VaultProviderAssignment], project_id: &str, environment_id: &str) {
    if let Some(a) = assignments.iter_mut().find(|a| a.project_id == project_id) {
        if a.environment_ids.iter().any(|e| e == environment_id) {
            a.environment_ids.retain(|e| e != environment_id);
        } else {
            a.environment_ids.push(environment_id.to_string());
        }
    }
}

/// `extractErrorMessage`: se a mensaxe é a lista de `issues` de zod, xúntaas.
pub fn extract_error_message(message: &str) -> String {
    if let Ok(Value::Array(issues)) = serde_json::from_str::<Value>(message) {
        return issues
            .iter()
            .filter_map(|i| i.get("message").and_then(Value::as_str))
            .filter(|m| !m.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
    }
    message.to_string()
}

/// `<HandleVaultProvider vaultProviderId? />`: abre o diálogo.
pub fn open(vault_provider_id: Option<String>, on_saved: OnChange, window: &mut Window, cx: &mut App) {
    let editing = vault_provider_id.is_some();
    let view = cx.new(|cx| HandleVaultProvider::new(vault_provider_id, on_saved, window, cx));
    let name = view.read(cx).inputs["name"].clone();
    window.open_dialog(cx, move |dialog, _, _| {
        // `sm:max-w-lg`
        dialog
            .w(px(512.))
            .title(
                ui::dialog_header(if editing { "Update Vault Provider" } else { "Add Vault Provider" }, None).child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::NORMAL)
                        .text_color(color::muted_foreground())
                        .child(
                            "Reference secrets in your environment variables with ${{vault.<name>.<secret>}}. Secrets are fetched at deploy time and never stored in Dokploy.",
                        ),
                ),
            )
            .child(view.clone())
    });
    window.defer(cx, move |window, cx| name.update(cx, |s, cx| s.focus(window, cx)));
}

pub struct HandleVaultProvider {
    vault_provider_id: Option<String>,
    provider: Entity<SelectState>,
    scaleway_region: Entity<SelectState>,
    inputs: HashMap<&'static str, Entity<InputState>>,
    /// `form.watch("providerType")`
    provider_type: String,
    assignments: Vec<VaultProviderAssignment>,
    /// `api.project.all`
    projects: Vec<Project>,
    errors: HashMap<&'static str, &'static str>,
    error: Option<SharedString>,
    pending: bool,
    testing: bool,
    on_saved: OnChange,
    _subscriptions: Vec<Subscription>,
}

impl HandleVaultProvider {
    fn new(vault_provider_id: Option<String>, on_saved: OnChange, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let placeholders: HashMap<&str, &str> = HashMap::from([
            ("name", "prod-vault"),
            ("url", "https://vault.example.com:8200"),
            ("mount", "secret"),
            ("namespace", "admin"),
            ("siteUrl", "https://app.infisical.com"),
            ("environmentSlug", "prod"),
            ("secretPath", "/"),
            ("region", "us-east-1"),
            ("awsEndpoint", "http://localhost:4566"),
            ("parameterPath", "/production/my-app"),
            ("vaultUri", "https://my-vault.vault.azure.net"),
            ("serviceToken", "dp.st..."),
            ("dopplerProject", "my-project"),
            ("dopplerConfig", "prd"),
            ("scalewayProjectId", "00000000-0000-0000-0000-000000000000"),
            ("scalewayApiUrl", "https://api.scaleway.com"),
            ("phaseAppId", "00000000-0000-0000-0000-000000000000"),
            ("phaseEnv", "Production"),
            ("phasePath", "/"),
            ("phaseApiUrl", "https://api.phase.dev"),
        ]);
        let defaults = VaultForm::default();
        let inputs: HashMap<&'static str, Entity<InputState>> = DEFAULTS
            .iter()
            .filter(|(k, _)| *k != "scalewayRegion")
            .map(|(k, _)| {
                let placeholder = SharedString::from(placeholders.get(k).copied().unwrap_or("").to_string());
                let masked = PASSWORDS.contains(k);
                let value = SharedString::from(defaults.get(k).to_string());
                let state = cx.new(|cx| {
                    let mut s = InputState::new(window, cx).placeholder(placeholder).masked(masked);
                    s.set_value(value, window, cx);
                    s
                });
                (*k, state)
            })
            .collect();
        let provider = select_field::state("hashicorp", PROVIDER_LABELS, window, cx);
        let scaleway_region = select_field::state(
            "fr-par",
            [("fr-par", "fr-par"), ("nl-ams", "nl-ams"), ("pl-waw", "pl-waw")],
            window,
            cx,
        );
        let subscriptions = vec![cx.subscribe(&provider, |this, _, event: &select_field::Event, cx| {
            let select_field::Event::Confirm(value) = event;
            if let Some(value) = value {
                this.provider_type = value.clone();
                cx.notify();
            }
        })];

        // `api.project.all`
        ui::fetch(cx, |c| async move { project::all(&c).await }, |this: &mut Self, r, _| {
            this.projects = r.unwrap_or_default();
        });

        // `api.vaultProvider.one` ao editar → `form.reset(...)`.
        if let Some(id) = vault_provider_id.clone() {
            let request = api::call(cx, move |c| async move { vault_provider::one(&c, &id).await });
            cx.spawn_in(window, async move |this, cx| {
                if let Ok(provider) = request.await {
                    this.update_in(cx, |this, window, cx| this.reset(&provider, window, cx)).ok();
                }
            })
            .detach();
        }

        Self {
            vault_provider_id,
            provider,
            scaleway_region,
            inputs,
            provider_type: "hashicorp".into(),
            assignments: Vec::new(),
            projects: Vec::new(),
            errors: HashMap::new(),
            error: None,
            pending: false,
            testing: false,
            on_saved,
            _subscriptions: subscriptions,
        }
    }

    fn reset(&mut self, provider: &VaultProvider, window: &mut Window, cx: &mut Context<Self>) {
        let values = VaultForm::from_provider(provider);
        for (key, state) in &self.inputs {
            form::set_input(state, values.get(key).to_string(), window, cx);
        }
        select_field::set_value(&self.scaleway_region, values.get("scalewayRegion"), window, cx);
        select_field::set_value(&self.provider, &values.provider_type, window, cx);
        self.provider_type = values.provider_type;
        self.assignments = provider.assignments.clone();
        cx.notify();
    }

    /// `form.getValues()`
    fn values(&self, cx: &App) -> VaultForm {
        let mut values = VaultForm {
            provider_type: self.provider_type.clone(),
            fields: HashMap::new(),
        };
        for (key, state) in &self.inputs {
            values.fields.insert(key, state.read(cx).value().to_string());
        }
        values.fields.insert("scalewayRegion", select_field::value(&self.scaleway_region, cx));
        values
    }

    /// `form.trigger()` / `handleSubmit`: valida e devolve os valores se son correctos.
    fn validated(&mut self, cx: &mut Context<Self>) -> Option<VaultForm> {
        let values = self.values(cx);
        self.errors = values.validate();
        cx.notify();
        self.errors.is_empty().then_some(values)
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let Some(values) = self.validated(cx) else { return };
        self.pending = true;
        self.error = None;
        let input = VaultProviderInput {
            vault_provider_id: self.vault_provider_id.clone(),
            name: values.get("name").to_string(),
            config: values.build_config(),
            assignments: self.assignments.clone(),
        };
        let editing = input.vault_provider_id.is_some();
        let request = api::call(cx, move |c| async move {
            if editing {
                vault_provider::update(&c, &input).await
            } else {
                vault_provider::create(&c, &input).await
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success(
                            if editing { "Vault provider updated" } else { "Vault provider created" },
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
        let Some(values) = self.validated(cx) else { return };
        self.testing = true;
        let config = values.build_config();
        let id = self.vault_provider_id.clone();
        let request =
            api::call(cx, move |c| async move { vault_provider::test_connection(&c, &config, id.as_deref()).await });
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

    /// `<FormField name=key>` con `Input`, descrición opcional e `FormMessage`.
    fn field(&self, key: &'static str, label: &'static str, desc: Option<&'static str>) -> Div {
        form::item()
            .flex_1()
            .child(form::label(label))
            .child(form::text_input(&self.inputs[key]))
            .when_some(desc, |el, d| el.child(form::description(d)))
            .when_some(self.errors.get(key).copied(), |el, e| el.child(form::message(e)))
    }

    /// `grid grid-cols-2 gap-4`
    fn pair(a: Div, b: Div) -> Div {
        div().flex().gap_4().items_start().child(a).child(b)
    }

    fn provider_fields(&self) -> Vec<Div> {
        let f = |k, l| self.field(k, l, None);
        match self.provider_type.as_str() {
            "hashicorp" => vec![
                f("url", "Vault URL"),
                f("token", "Token"),
                Self::pair(f("mount", "KV Mount"), f("namespace", "Namespace (optional)")),
                form::description("Reference format: ${{vault.<name>.path/to/secret:FIELD}}"),
            ],
            "infisical" => vec![
                f("siteUrl", "Site URL"),
                Self::pair(f("clientId", "Client ID"), f("clientSecret", "Client Secret")),
                Self::pair(f("projectId", "Project ID"), f("environmentSlug", "Environment")),
                f("secretPath", "Secret Path"),
            ],
            t @ ("aws" | "aws-parameter-store") => {
                let mut fields = vec![
                    f("region", "Region"),
                    f("accessKeyId", "Access Key ID"),
                    f("secretAccessKey", "Secret Access Key"),
                    self.field(
                        "awsEndpoint",
                        "Endpoint (optional)",
                        Some("Custom endpoint for VPC endpoints or API-compatible emulators"),
                    ),
                ];
                if t == "aws-parameter-store" {
                    fields.push(self.field(
                        "parameterPath",
                        "Discovery path (optional)",
                        Some("Limits parameter browsing and autocomplete to this hierarchy. IAM permissions remain the security boundary."),
                    ));
                    fields.push(form::description(
                        "Reference format: ${{vault.<name>./path/to/parameter}}. SecureString parameters are decrypted automatically. Resolution requires ssm:GetParameters. Discovery requires ssm:DescribeParameters. Customer-managed KMS keys also require kms:Decrypt.",
                    ));
                } else {
                    fields.push(form::description(
                        "Reference format: ${{vault.<name>.secret-name}} or ${{vault.<name>.secret-name:field}} for JSON secrets",
                    ));
                }
                fields
            }
            "azure" => vec![
                f("vaultUri", "Vault URI"),
                f("tenantId", "Tenant ID"),
                Self::pair(f("azureClientId", "Client ID"), f("azureClientSecret", "Client Secret")),
                form::description(
                    "App Registration with the \"Key Vault Secrets User\" role on the vault. Reference format: ${{vault.<name>.secret-name}}",
                ),
            ],
            "doppler" => vec![
                self.field(
                    "serviceToken",
                    "Token",
                    Some("Service tokens (dp.st.) are recommended: read-only and scoped to a single project + config"),
                ),
                Self::pair(f("dopplerProject", "Project (optional)"), f("dopplerConfig", "Config (optional)")),
                form::description(
                    "Only needed for personal (dp.pt.) or CLI (dp.ct.) tokens — service tokens already carry them",
                ),
            ],
            "scaleway" => vec![
                Self::pair(
                    form::item()
                        .flex_1()
                        .child(form::label("Region"))
                        .child(select_field::select(&self.scaleway_region, "fr-par"))
                        .when_some(self.errors.get("scalewayRegion").copied(), |el, e| el.child(form::message(e))),
                    f("scalewayProjectId", "Project ID"),
                ),
                self.field(
                    "scalewaySecretKey",
                    "Secret Key",
                    Some("The secret key of an API key with the SecretManagerReadOnly permission set"),
                ),
                f("scalewayApiUrl", "API URL"),
                form::description(
                    "Reference format: ${{vault.<name>.secret-name}}, ${{vault.<name>.folder/secret-name}} for secrets in a path, or ${{vault.<name>.secret-name:field}} for JSON secrets",
                ),
            ],
            "phase" => vec![
                self.field(
                    "phaseToken",
                    "Service Account REST API Token",
                    Some("Use the REST API token from a Service Account — not the CLI/SDK pss_* token. Paste the token only, without the ServiceAccount prefix. The Phase App must have Server-side Encryption (SSE) enabled."),
                ),
                Self::pair(f("phaseAppId", "App ID"), f("phaseEnv", "Environment")),
                f("phasePath", "Secret Path"),
                self.field(
                    "phaseApiUrl",
                    "API URL",
                    Some("Self-hosted Phase defaults to ${HTTP_PROTOCOL}${HOST}/service/public"),
                ),
                form::description("Reference format: ${{vault.<name>.SECRET_KEY}}"),
            ],
            _ => Vec::new(),
        }
    }

    fn access(&self, cx: &mut Context<Self>) -> Div {
        let all = self.assignments.len() == self.projects.len();
        let muted = color::muted_foreground();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(form::label("Access"))
                    .child(
                        Button::new("vault-access-all")
                            .variant(Variant::Ghost)
                            .size(Size::Sm)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.assignments = if this.assignments.len() == this.projects.len() {
                                    Vec::new()
                                } else {
                                    this.projects
                                        .iter()
                                        .map(|p| VaultProviderAssignment {
                                            project_id: p.project_id.clone(),
                                            environment_ids: Vec::new(),
                                        })
                                        .collect()
                                };
                                cx.notify();
                            }))
                            .child(div().text_xs().child(if all { "Clear all" } else { "Access all" })),
                    ),
            )
            .child(form::description(
                "This provider can only be referenced from the selected projects. Pick environments to narrow it further — none selected means all environments of that project.",
            ))
            .child(div().flex().flex_col().gap_2().children(self.projects.iter().enumerate().map(|(pi, p)| {
                let assignment = self.assignments.iter().find(|a| a.project_id == p.project_id).cloned();
                let project_id = p.project_id.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        Checkbox::new(("vault-project", pi))
                            .checked(assignment.is_some())
                            .label(p.name.clone())
                            .on_click(cx.listener(move |this, _: &bool, _, cx| {
                                toggle_project(&mut this.assignments, &project_id);
                                cx.notify();
                            })),
                    )
                    .when_some(assignment, |el, a| {
                        el.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_3()
                                .pl_6()
                                .children(p.environments.iter().enumerate().map(|(ei, e)| {
                                    let (project_id, environment_id) = (p.project_id.clone(), e.environment_id.clone());
                                    Checkbox::new(("vault-env", pi * 1000 + ei))
                                        .checked(a.environment_ids.contains(&e.environment_id))
                                        .label(e.name.clone())
                                        .text_xs()
                                        .text_color(muted)
                                        .on_click(cx.listener(move |this, _: &bool, _, cx| {
                                            toggle_environment(&mut this.assignments, &project_id, &environment_id);
                                            cx.notify();
                                        }))
                                }))
                                .when(a.environment_ids.is_empty(), |el| {
                                    el.child(div().text_xs().italic().text_color(muted).child("All environments"))
                                }),
                        )
                    })
            })))
    }
}

impl Render for HandleVaultProvider {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editing = self.vault_provider_id.is_some();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(self.field("name", "Name", None))
            .child(
                form::item()
                    .child(form::label("Provider"))
                    // Ao editar non se cambia o tipo (`disabled={!!vaultProviderId}`).
                    .child(select_field::select(&self.provider, "Select a provider").disabled(editing)),
            )
            .children(self.provider_fields())
            .child(self.access(cx))
            // `DialogFooter className="flex w-full flex-row justify-between gap-2"`
            .child(
                div()
                    .flex()
                    .w_full()
                    .justify_between()
                    .gap_2()
                    .child(
                        Button::new("vault-test-connection")
                            .variant(Variant::Secondary)
                            .loading(self.testing)
                            .on_click(cx.listener(|this, _, window, cx| this.test_connection(window, cx)))
                            .child("Test Connection"),
                    )
                    .child(
                        Button::new("vault-submit")
                            .loading(self.pending)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .child(if editing { "Update" } else { "Create" }),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{MASK, VaultForm, VaultProvider, extract_error_message, is_valid_url, toggle_environment, toggle_project};
    use serde_json::json;

    fn form(provider_type: &str, fields: &[(&'static str, &str)]) -> VaultForm {
        let mut f = VaultForm {
            provider_type: provider_type.into(),
            ..Default::default()
        };
        for (k, v) in fields {
            f.fields.insert(k, v.to_string());
        }
        f
    }

    #[test]
    fn urls_like_new_url() {
        assert!(is_valid_url("https://vault.example.com:8200"));
        assert!(is_valid_url("http://localhost:4566"));
        assert!(!is_valid_url("vault.example.com"));
        assert!(!is_valid_url("https://"));
        assert!(!is_valid_url("http://host:99999"));
    }

    #[test]
    fn name_rules() {
        assert_eq!(form("hashicorp", &[]).validate().get("name"), Some(&"Name is required"));
        let e = form("hashicorp", &[("name", "prod vault")]).validate();
        assert!(e["name"].starts_with("Only letters"));
    }

    #[test]
    fn required_and_url_fields() {
        let e = form("hashicorp", &[("name", "v"), ("mount", "")]).validate();
        assert_eq!(e["url"], "Vault URL is required");
        assert_eq!(e["token"], "Token is required");
        assert_eq!(e["mount"], "Mount is required");
        let e = form("hashicorp", &[("name", "v"), ("url", "nope"), ("token", "t")]).validate();
        assert_eq!(e["url"], "Enter a valid URL (e.g. https://vault.example.com:8200)");
        let e = form("aws-parameter-store", &[("parameterPath", "prod")]).validate();
        assert_eq!(e["parameterPath"], "Parameter discovery path must start with /");
        assert_eq!(e["region"], "Region is required");
        assert!(form("scaleway", &[("name", "s"), ("scalewayProjectId", "p"), ("scalewaySecretKey", "k")])
            .validate()
            .is_empty());
    }

    #[test]
    fn doppler_personal_tokens_need_project_and_config() {
        let e = form("doppler", &[("name", "d"), ("serviceToken", "dp.pt.abc")]).validate();
        assert_eq!(e["dopplerProject"], "Required for personal/CLI tokens (dp.pt. / dp.ct.)");
        assert!(form("doppler", &[("name", "d"), ("serviceToken", "dp.st.abc")]).validate().is_empty());
        assert!(form("doppler", &[("name", "d"), ("serviceToken", MASK)]).validate().is_empty());
    }

    #[test]
    fn build_config_per_provider() {
        let c = form("hashicorp", &[("url", "https://v"), ("token", "t"), ("mount", "")]).build_config();
        assert_eq!(c, json!({ "providerType": "hashicorp", "url": "https://v", "token": "t", "mount": "secret" }));
        let c = form("aws-parameter-store", &[("region", "r"), ("parameterPath", "  /a ")]).build_config();
        assert_eq!(c["parameterPath"], "/a");
        assert!(c.get("endpoint").is_none());
        let c = form("azure", &[("azureClientId", "id")]).build_config();
        assert_eq!(c["clientId"], "id");
        let c = form("phase", &[]).build_config();
        assert_eq!(c["path"], "/");
        assert_eq!(c["apiUrl"], "https://api.phase.dev");
    }

    #[test]
    fn reset_from_saved_provider() {
        let provider = VaultProvider {
            name: "az".into(),
            provider_type: "azure".into(),
            config: serde_json::from_value(json!({
                "providerType": "azure", "vaultUri": "https://x.vault.azure.net",
                "tenantId": "t", "clientId": "c", "clientSecret": MASK
            }))
            .unwrap(),
            ..Default::default()
        };
        let f = VaultForm::from_provider(&provider);
        assert_eq!(f.provider_type, "azure");
        assert_eq!(f.get("azureClientId"), "c");
        assert_eq!(f.get("azureClientSecret"), MASK);
        assert_eq!(f.get("mount"), "secret");
        assert_eq!(f.build_config()["clientSecret"], MASK);
    }

    #[test]
    fn assignments_toggle() {
        let mut a = Vec::new();
        toggle_project(&mut a, "p1");
        toggle_environment(&mut a, "p1", "e1");
        assert_eq!(a[0].environment_ids, vec!["e1".to_string()]);
        toggle_environment(&mut a, "p1", "e1");
        assert!(a[0].environment_ids.is_empty());
        toggle_project(&mut a, "p1");
        assert!(a.is_empty());
    }

    #[test]
    fn zod_issue_messages() {
        assert_eq!(extract_error_message(r#"[{"message":"a"},{"message":"b"}]"#), "a, b");
        assert_eq!(extract_error_message("plain"), "plain");
    }
}
