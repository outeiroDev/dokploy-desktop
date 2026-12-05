//! ≈ `components/dashboard/settings/notifications/handle-notifications.tsx`: diálogo para
//! crear ou actualizar unha notificación (provedor, campos, eventos e "Test Notification").
//!
//! En Dokploy cada provedor repite o seu bloque de `FormField`, `form.reset`, `mutateAsync`
//! e `test*Connection`. Aquí `notificationSchema` + `notificationsMap` son unha táboa
//! (`NOTIFICATIONS_MAP`): engadir un provedor é engadir unha entrada con `Field`s.

use std::collections::HashMap;

use dokploy_api::routers::notification;
use dokploy_api::schema::notification::{Events, Notification, NotificationType};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Map, Value};

use crate::components::dashboard::application::domains::compose_services::api_message;
use crate::components::dashboard::application::form;
use crate::components::icons::notification_icons::notification_icon;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon, trash_2};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::{Callback, api, session};

// --- notificationSchema / notificationsMap ---

/// Tipo de control dun campo do provedor.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    /// `type="password"`
    Password,
    /// `z.number().min(min).max(max)`; `default` cando vai baleiro.
    Number { default: Option<i64>, min: i64, max: i64 },
    /// `Switch` (`decoration`, por defecto `true`).
    Switch,
    /// `toAddresses`: lista de correos con "Add" / "Remove".
    Emails,
    /// `headers`: pares clave/valor que se envían como `Record<string, string>`.
    Headers,
}

/// Un `FormField` do provedor. `key` é o nome do campo na API de Dokploy.
#[derive(Clone, Copy)]
pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub placeholder: &'static str,
    pub description: Option<&'static str>,
    pub kind: Kind,
    /// Mensaxe de zod se vai baleiro (`min(1, { message })`).
    pub required: Option<&'static str>,
    /// Baleiro → sen enviar (`|| undefined`); se non, envíase `""`.
    pub omit_empty: bool,
    /// `.email({ message: "Email is invalid" })`
    pub email: bool,
    /// Medio ancho: dous seguidos van na mesma fila (`flex md:flex-row gap-2`).
    pub half: bool,
    /// Só con `priority === 2` (Pushover: `retry` e `expire`).
    pub emergency: bool,
}

const fn field(key: &'static str, label: &'static str, placeholder: &'static str, kind: Kind) -> Field {
    Field {
        key,
        label,
        placeholder,
        description: None,
        kind,
        required: None,
        omit_empty: false,
        email: false,
        half: false,
        emergency: false,
    }
}

const fn text(key: &'static str, label: &'static str, placeholder: &'static str) -> Field {
    field(key, label, placeholder, Kind::Text)
}

const fn password(key: &'static str, label: &'static str, placeholder: &'static str) -> Field {
    field(key, label, placeholder, Kind::Password)
}

const fn number(
    key: &'static str,
    label: &'static str,
    placeholder: &'static str,
    default: Option<i64>,
    min: i64,
    max: i64,
) -> Field {
    field(key, label, placeholder, Kind::Number { default, min, max })
}

impl Field {
    const fn required(mut self, message: &'static str) -> Self {
        self.required = Some(message);
        self
    }

    const fn describe(mut self, description: &'static str) -> Self {
        self.description = Some(description);
        self
    }

    const fn omit_empty(mut self) -> Self {
        self.omit_empty = true;
        self
    }

    const fn email(mut self) -> Self {
        self.email = true;
        self
    }

    const fn half(mut self) -> Self {
        self.half = true;
        self
    }

    const fn emergency(mut self) -> Self {
        self.emergency = true;
        self
    }
}

const WEBHOOK_REQUIRED: &str = "Webhook URL is required";
const SERVER_URL_REQUIRED: &str = "Server URL is required";
const DECORATION: Field = field("decoration", "Decoration", "", Kind::Switch).describe("Decorate the notification with emojis.");
const TO_ADDRESSES: Field =
    field("toAddresses", "To Addresses", "email@example.com", Kind::Emails).required("At least one email is required");
const FROM_ADDRESS: Field = text("fromAddress", "From Address", "from@example.com").required("From Address is required");
const EMERGENCY_REQUIRED: &str = "Retry and expire are required for emergency priority (2)";

/// Entrada de `notificationsMap` (+ os campos de `notificationSchema`).
pub struct Provider {
    pub kind: NotificationType,
    pub label: &'static str,
    /// Tamaño da icona na grella "Select a provider" (`size-8`, `size-9`, `size={29}`).
    pub icon_size: f32,
    /// Tamaño na lista de `ShowNotifications` (Pushover non ten icona alí en Dokploy).
    pub list_icon_size: Option<f32>,
    pub fields: &'static [Field],
}

/// `notificationsMap`, na mesma orde.
pub const NOTIFICATIONS_MAP: &[Provider] = &[
    Provider {
        kind: NotificationType::Slack,
        label: "Slack",
        icon_size: 32.,
        list_icon_size: Some(24.),
        fields: &[
            text("webhookUrl", "Webhook URL", "https://hooks.slack.com/services/...")
                .required(WEBHOOK_REQUIRED),
            text("channel", "Channel", "Channel"),
        ],
    },
    Provider {
        kind: NotificationType::Telegram,
        label: "Telegram",
        icon_size: 36.,
        list_icon_size: Some(28.),
        fields: &[
            text("botToken", "Bot Token", "6660491268:AAFMGmajZOVewpMNZCgJr5H7cpXpoZPgvXw").required("Bot Token is required"),
            text("chatId", "Chat ID", "431231869").required("Chat ID is required"),
            text("messageThreadId", "Message Thread ID", "11")
                .describe("Optional. Use it when you want to send notifications to a specific topic in a group."),
        ],
    },
    Provider {
        kind: NotificationType::Discord,
        label: "Discord",
        icon_size: 36.,
        list_icon_size: Some(28.),
        fields: &[
            text("webhookUrl", "Webhook URL", "https://discord.com/api/webhooks/123456789/ABCDEFGHIJKLMNOPQRSTUVWXYZ")
                .required(WEBHOOK_REQUIRED),
            DECORATION,
        ],
    },
    Provider {
        kind: NotificationType::Lark,
        label: "Lark",
        icon_size: 36.,
        list_icon_size: Some(28.),
        fields: &[
            text("webhookUrl", "Webhook URL", "https://open.larksuite.com/open-apis/bot/v2/hook/xxxxxxxxxxxxxxxxxxxxxxxx")
                .required(WEBHOOK_REQUIRED),
        ],
    },
    Provider {
        kind: NotificationType::Teams,
        label: "Microsoft Teams",
        icon_size: 36.,
        list_icon_size: Some(28.),
        fields: &[text("webhookUrl", "Webhook URL", "https://xxx.webhook.office.com/webhookb2/...")
            .required(WEBHOOK_REQUIRED)
            .describe(
                "Incoming Webhook URL from a Teams channel. Add an Incoming Webhook in your channel settings to get the URL.",
            )],
    },
    Provider {
        kind: NotificationType::Email,
        label: "Email",
        icon_size: 29.,
        list_icon_size: Some(24.),
        fields: &[
            text("smtpServer", "SMTP Server", "smtp.gmail.com").required("SMTP Server is required").half(),
            number("smtpPort", "SMTP Port", "587", None, 1, 65535).required("SMTP Port is required").half(),
            text("username", "Username", "username").required("Username is required").half(),
            password("password", "Password", "******************").required("Password is required").half(),
            FROM_ADDRESS,
            TO_ADDRESSES,
        ],
    },
    Provider {
        kind: NotificationType::Resend,
        label: "Resend",
        icon_size: 32.,
        list_icon_size: Some(24.),
        fields: &[
            password("apiKey", "API Key", "re_********").required("API Key is required"),
            FROM_ADDRESS.email(),
            TO_ADDRESSES,
        ],
    },
    Provider {
        kind: NotificationType::Gotify,
        label: "Gotify",
        icon_size: 32.,
        list_icon_size: Some(24.),
        fields: &[
            text("serverUrl", "Server URL", "https://gotify.example.com").required(SERVER_URL_REQUIRED),
            text("appToken", "App Token", "AzxcvbnmKjhgfdsa...").required("App Token is required"),
            number("priority", "Priority", "5", Some(5), 1, 10).describe("Message priority (1-10, default: 5)"),
            DECORATION,
        ],
    },
    Provider {
        kind: NotificationType::Ntfy,
        label: "ntfy",
        icon_size: 32.,
        list_icon_size: Some(24.),
        fields: &[
            text("serverUrl", "Server URL", "https://ntfy.sh").required(SERVER_URL_REQUIRED),
            text("topic", "Topic", "deployments").required("Topic is required"),
            text("accessToken", "Access Token", "AzxcvbnmKjhgfdsa...").describe("Optional. Leave blank for public topics."),
            number("priority", "Priority", "3", Some(3), 1, 5).describe("Message priority (1-5, default: 3)"),
        ],
    },
    Provider {
        kind: NotificationType::Mattermost,
        label: "Mattermost",
        icon_size: 32.,
        list_icon_size: Some(28.),
        fields: &[
            text("webhookUrl", "Webhook URL", "https://your-mattermost.com/hooks/xxx-generatedkey-xxx")
                .required(WEBHOOK_REQUIRED),
            text("channel", "Channel", "deployments")
                .describe("Optional. Channel to post to (without #).")
                .omit_empty(),
            text("username", "Username", "Dokploy")
                .describe("Optional. Display name for the webhook.")
                .omit_empty(),
        ],
    },
    Provider {
        kind: NotificationType::Pushover,
        label: "Pushover",
        icon_size: 32.,
        list_icon_size: None,
        fields: &[
            text("userKey", "User Key", "ub3de9kl2q...").required("User Key is required"),
            text("apiToken", "API Token", "a3d9k2q7m4...").required("API Token is required"),
            number("priority", "Priority", "0", Some(0), -2, 2)
                .describe("Message priority (-2 to 2, default: 0, emergency: 2)"),
            number("retry", "Retry (seconds)", "30", None, 30, i64::MAX)
                .describe("How often (in seconds) to retry. Minimum 30 seconds.")
                .emergency(),
            number("expire", "Expire (seconds)", "3600", None, 1, 10800)
                .describe("How long to keep retrying (max 10800 seconds / 3 hours).")
                .emergency(),
        ],
    },
    Provider {
        kind: NotificationType::Custom,
        label: "Custom",
        icon_size: 29.,
        list_icon_size: Some(24.),
        fields: &[
            text("endpoint", "Webhook URL", "https://api.example.com/webhook")
                .required("Endpoint URL is required")
                .describe("The URL where POST requests will be sent with notification data."),
            field("headers", "Headers", "", Kind::Headers)
                .describe("Optional. Custom headers for your POST request (e.g., Authorization, Content-Type)."),
        ],
    },
];

/// A entrada de `NOTIFICATIONS_MAP` dun tipo.
pub fn provider(kind: NotificationType) -> &'static Provider {
    NOTIFICATIONS_MAP
        .iter()
        .find(|p| p.kind == kind)
        .expect("todos os NotificationType están en NOTIFICATIONS_MAP")
}

/// Onde se mostra un evento: `dokployRestart` só fóra da nube, `serverThreshold` só na nube.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    All,
    SelfHosted,
    Cloud,
}

type EventField = fn(&mut Events) -> &mut bool;

/// "Select the actions.": (título, descrición, onde, campo).
const EVENTS: [(&str, &str, Scope, EventField); 8] = [
    ("App Deploy", "Trigger the action when an app is deployed.", Scope::All, |e| &mut e.app_deploy),
    ("App Build Error", "Trigger the action when the build fails.", Scope::All, |e| &mut e.app_build_error),
    (
        "Database Backup",
        "Trigger the action when a database backup is created.",
        Scope::All,
        |e| &mut e.database_backup,
    ),
    (
        "Dokploy Backup",
        "Trigger the action when a Dokploy backup is created.",
        Scope::All,
        |e| &mut e.dokploy_backup,
    ),
    (
        "Volume Backup",
        "Trigger the action when a volume backup is created.",
        Scope::All,
        |e| &mut e.volume_backup,
    ),
    (
        "Docker Cleanup",
        "Trigger the action when Docker cleanup is performed.",
        Scope::All,
        |e| &mut e.docker_cleanup,
    ),
    (
        "Dokploy Restart",
        "Trigger the action when Dokploy is restarted.",
        Scope::SelfHosted,
        |e| &mut e.dokploy_restart,
    ),
    (
        "Server Threshold",
        "Trigger the action when the server threshold is reached.",
        Scope::Cloud,
        |e| &mut e.server_threshold,
    ),
];

/// `z.string().email()` (comprobación sinxela: `local@dominio.tld`).
fn is_email(value: &str) -> bool {
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.contains('@')
        && !value.contains(char::is_whitespace)
        && domain.split('.').count() >= 2
        && domain.split('.').all(|part| !part.is_empty())
}

/// Valida un número coma o `z.number().min().max()` de zod 4.
fn parse_number(raw: &str, min: i64, max: i64) -> Result<i64, String> {
    let n: i64 = raw.trim().parse().map_err(|_| "Invalid input: expected number, received NaN".to_string())?;
    if n < min {
        return Err(format!("Too small: expected number to be >={min}"));
    }
    if n > max {
        return Err(format!("Too big: expected number to be <={max}"));
    }
    Ok(n)
}

// --- Estado do formulario ---

/// Valor dun campo. As claves compártense entre provedores (`webhookUrl`, `priority`...)
/// coma no `useForm` de Dokploy, así que cambiar de provedor conserva o escrito.
enum Slot {
    Input(Entity<InputState>),
    Switch(bool),
    Emails(Vec<Entity<InputState>>),
    Headers(Vec<(Entity<InputState>, Entity<InputState>)>),
}

pub struct HandleNotifications {
    notification_id: Option<String>,
    /// `api.notification.one` (para os `<tipo>Id` ao actualizar).
    notification: Option<Notification>,
    kind: NotificationType,
    name: Entity<InputState>,
    slots: HashMap<&'static str, Slot>,
    events: Events,
    errors: HashMap<String, SharedString>,
    /// `activeMutation[type].isError`: o erro da última mutation dese provedor.
    mutation_error: Option<(NotificationType, SharedString)>,
    submitting: bool,
    testing: bool,
    on_saved: Callback,
    _subs: Vec<Subscription>,
}

/// Abre o diálogo. `notification_id` = `None` crea; `Some` actualiza.
pub fn open(notification_id: Option<String>, on_saved: Callback, window: &mut Window, cx: &mut App) {
    let editing = notification_id.is_some();
    let view = cx.new(|cx| HandleNotifications::new(notification_id, on_saved, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(768.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(if editing { "Update Notification" } else { "Add Notification" }),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child(if editing {
                                "Update your notification providers for multiple channels."
                            } else {
                                "Create new notification providers for multiple channels."
                            }),
                    ),
            )
            .child(view.clone())
    });
}

impl HandleNotifications {
    fn new(notification_id: Option<String>, on_saved: Callback, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Name"));
        let mut this = Self {
            notification_id: notification_id.clone(),
            notification: None,
            kind: NotificationType::Slack,
            name,
            slots: HashMap::new(),
            events: Events::default(),
            errors: HashMap::new(),
            mutation_error: None,
            submitting: false,
            testing: false,
            on_saved,
            _subs: Vec::new(),
        };
        this.ensure_slots(window, cx);

        // `api.notification.one` + `form.reset(...)`.
        if let Some(id) = notification_id {
            let request = api::call(cx, move |c| async move { notification::one(&c, &id).await });
            cx.spawn_in(window, async move |this, cx| {
                if let Ok(n) = request.await {
                    this.update_in(cx, |this, window, cx| this.fill(n, window, cx)).ok();
                }
            })
            .detach();
        }
        this
    }

    fn input(&mut self, placeholder: &'static str, masked: bool, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        let state = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).masked(masked));
        // `form.watch("priority")`: re-pintar para amosar/agochar retry e expire.
        self._subs.push(cx.subscribe(&state, |_, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                cx.notify();
            }
        }));
        state
    }

    /// Crea os campos do provedor actual que aínda non existen.
    fn ensure_slots(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for f in provider(self.kind).fields {
            if self.slots.contains_key(f.key) {
                continue;
            }
            let slot = match f.kind {
                Kind::Text | Kind::Number { .. } => Slot::Input(self.input(f.placeholder, false, window, cx)),
                Kind::Password => Slot::Input(self.input(f.placeholder, true, window, cx)),
                Kind::Switch => Slot::Switch(true),
                // `if ((type === "email" || type === "resend") && fields.length === 0) append("")`
                Kind::Emails => Slot::Emails(vec![self.input(f.placeholder, false, window, cx)]),
                Kind::Headers => Slot::Headers(Vec::new()),
            };
            self.slots.insert(f.key, slot);
        }
    }

    fn select(&mut self, kind: NotificationType, window: &mut Window, cx: &mut Context<Self>) {
        self.kind = kind;
        self.errors.clear();
        self.ensure_slots(window, cx);
        cx.notify();
    }

    /// `form.reset(...)` co que devolve `notification.one`.
    fn fill(&mut self, n: Notification, window: &mut Window, cx: &mut Context<Self>) {
        self.name.update(cx, |s, cx| s.set_value(n.name.clone(), window, cx));
        self.events = n.events;
        self.kind = n.notification_type;
        self.ensure_slots(window, cx);
        let values = n.provider().cloned().unwrap_or_default();
        for f in provider(self.kind).fields {
            let value = values.get(f.key).unwrap_or(&Value::Null);
            match f.kind {
                Kind::Emails => {
                    let list: Vec<String> = value
                        .as_array()
                        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                        .unwrap_or_default();
                    let inputs = list
                        .into_iter()
                        .map(|email| {
                            let state = self.input(f.placeholder, false, window, cx);
                            state.update(cx, |s, cx| s.set_value(email, window, cx));
                            state
                        })
                        .collect();
                    self.slots.insert(f.key, Slot::Emails(inputs));
                }
                Kind::Headers => {
                    let pairs = value
                        .as_object()
                        .map(|o| {
                            o.iter()
                                .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string()))
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default()
                        .into_iter()
                        .map(|(k, v)| {
                            let (key, val) = (self.input("Key", false, window, cx), self.input("Value", false, window, cx));
                            key.update(cx, |s, cx| s.set_value(k, window, cx));
                            val.update(cx, |s, cx| s.set_value(v, window, cx));
                            (key, val)
                        })
                        .collect();
                    self.slots.insert(f.key, Slot::Headers(pairs));
                }
                Kind::Switch => {
                    // `decoration ?? undefined` → o valor por defecto (`true`).
                    self.slots.insert(f.key, Slot::Switch(value.as_bool().unwrap_or(true)));
                }
                Kind::Text | Kind::Password | Kind::Number { .. } => {
                    let text = match value {
                        Value::String(s) => s.clone(),
                        Value::Number(n) => n.to_string(),
                        _ => String::new(),
                    };
                    if let Some(Slot::Input(state)) = self.slots.get(f.key) {
                        state.update(cx, |s, cx| s.set_value(text, window, cx));
                    }
                }
            }
        }
        self.notification = Some(n);
        cx.notify();
    }

    fn text(&self, key: &str, cx: &App) -> String {
        match self.slots.get(key) {
            Some(Slot::Input(state)) => state.read(cx).value().to_string(),
            _ => String::new(),
        }
    }

    /// `form.watch("priority") === 2` (Pushover).
    fn emergency(&self, cx: &App) -> bool {
        self.text("priority", cx).trim() == "2"
    }

    /// Campos visibles do provedor actual.
    fn visible_fields(&self, cx: &App) -> Vec<&'static Field> {
        let emergency = self.emergency(cx);
        provider(self.kind)
            .fields
            .iter()
            .filter(|f| !f.emergency || emergency)
            .collect()
    }

    /// `form.trigger()`: valida e devolve os campos do provedor tal como os envía Dokploy.
    fn validate(&mut self, cx: &App) -> Option<Map<String, Value>> {
        let mut errors: HashMap<String, SharedString> = HashMap::new();
        let mut out = Map::new();
        if self.name.read(cx).value().is_empty() {
            errors.insert("name".into(), "Name is required".into());
        }
        for f in self.visible_fields(cx) {
            match (&f.kind, self.slots.get(f.key)) {
                (Kind::Text | Kind::Password, Some(Slot::Input(state))) => {
                    let raw = state.read(cx).value().to_string();
                    let value = if f.email { raw.trim().to_string() } else { raw };
                    if value.is_empty() {
                        if let Some(message) = f.required {
                            errors.insert(f.key.into(), message.into());
                        } else if !f.omit_empty {
                            out.insert(f.key.into(), "".into());
                        }
                    } else if f.email && !is_email(&value) {
                        errors.insert(f.key.into(), "Email is invalid".into());
                    } else {
                        out.insert(f.key.into(), value.into());
                    }
                }
                (Kind::Number { default, min, max }, Some(Slot::Input(state))) => {
                    let raw = state.read(cx).value().to_string();
                    if raw.trim().is_empty() {
                        if let Some(d) = default {
                            out.insert(f.key.into(), (*d).into());
                        } else if let Some(message) = f.required {
                            errors.insert(f.key.into(), message.into());
                        }
                    } else {
                        match parse_number(&raw, *min, *max) {
                            Ok(n) => {
                                out.insert(f.key.into(), n.into());
                            }
                            Err(message) => {
                                errors.insert(f.key.into(), message.into());
                            }
                        }
                    }
                }
                (Kind::Switch, Some(Slot::Switch(on))) => {
                    out.insert(f.key.into(), (*on).into());
                }
                (Kind::Emails, Some(Slot::Emails(inputs))) => {
                    let mut list = Vec::new();
                    for (i, state) in inputs.iter().enumerate() {
                        let value = state.read(cx).value().trim().to_string();
                        if value.is_empty() {
                            errors.insert(format!("{}.{i}", f.key), "Email is required".into());
                        } else if !is_email(&value) {
                            errors.insert(format!("{}.{i}", f.key), "Email is invalid".into());
                        }
                        list.push(Value::from(value));
                    }
                    if list.is_empty()
                        && let Some(message) = f.required
                    {
                        errors.insert(f.key.into(), message.into());
                    }
                    out.insert(f.key.into(), list.into());
                }
                (Kind::Headers, Some(Slot::Headers(pairs))) => {
                    // `headers.reduce(...)`: as claves baleiras descártanse; sen cabeceiras, `undefined`.
                    let record: Map<String, Value> = pairs
                        .iter()
                        .map(|(k, v)| (k.read(cx).value().to_string(), v.read(cx).value().to_string()))
                        .filter(|(k, _)| !k.trim().is_empty())
                        .map(|(k, v)| (k, Value::from(v)))
                        .collect();
                    if !record.is_empty() {
                        out.insert(f.key.into(), record.into());
                    }
                }
                _ => {}
            }
        }
        self.errors = errors;
        self.errors.is_empty().then_some(out)
    }

    /// Pushover con prioridade 2 sen `retry` ou `expire`.
    fn missing_emergency(&self, fields: &Map<String, Value>, cx: &App) -> bool {
        self.emergency(cx)
            && provider(self.kind)
                .fields
                .iter()
                .any(|f| f.emergency && !fields.contains_key(f.key))
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.submitting {
            return;
        }
        let Some(mut input) = self.validate(cx) else {
            cx.notify();
            return;
        };
        if self.missing_emergency(&input, cx) {
            sonner::error(EMERGENCY_REQUIRED, cx);
            cx.notify();
            return;
        }
        input.insert("name".into(), self.name.read(cx).value().to_string().into());
        if let Ok(Value::Object(events)) = serde_json::to_value(self.events) {
            input.extend(events);
        }
        let kind = self.kind;
        if let Some(id) = &self.notification_id {
            // `notificationId` e `notification?.<tipo>Id || ""`.
            let provider_id = self
                .notification
                .as_ref()
                .and_then(|n| n.rest.get(&kind.id_field()))
                .and_then(Value::as_str)
                .unwrap_or_default();
            input.insert("notificationId".into(), id.clone().into());
            input.insert(kind.id_field(), provider_id.into());
        }
        let editing = self.notification_id.is_some();
        self.submitting = true;
        cx.notify();

        let request = api::call(cx, move |c| async move {
            if editing {
                notification::update(&c, kind, &input).await
            } else {
                notification::create(&c, kind, &input).await
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.submitting = false;
                match result {
                    Ok(()) => {
                        this.mutation_error = None;
                        sonner::success(if editing { "Notification Updated" } else { "Notification Created" }, None, cx);
                        window.close_dialog(cx);
                        (this.on_saved)(window, cx);
                    }
                    Err(err) => {
                        this.mutation_error = Some((kind, api_message(&err).into()));
                        sonner::error(
                            if editing { "Error updating a notification" } else { "Error creating a notification" },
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

    /// "Test Notification": `test<Tipo>Connection` cos campos do provedor.
    fn test(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.testing {
            return;
        }
        let Some(input) = self.validate(cx) else {
            cx.notify();
            return;
        };
        if self.missing_emergency(&input, cx) {
            sonner::error(format!("Error testing the provider: {EMERGENCY_REQUIRED}"), cx);
            cx.notify();
            return;
        }
        let kind = self.kind;
        self.testing = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { notification::test_connection(&c, kind, &input).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, _, cx| {
                this.testing = false;
                match result {
                    Ok(()) => {
                        sonner::success("Connection Success", None, cx);
                    }
                    Err(err) => {
                        sonner::error(format!("Error testing the provider: {}", api_message(&err)), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    // --- Render ---

    fn error(&self, key: &str) -> Option<SharedString> {
        self.errors.get(key).cloned()
    }

    /// `RadioGroup` de provedores (`grid-cols-4 gap-4`, cada un `h-24 border-2 rounded-md`).
    fn render_providers(&self, cx: &Context<Self>) -> Div {
        let tiles = NOTIFICATIONS_MAP.iter().map(|p| {
            let checked = p.kind == self.kind;
            let kind = p.kind;
            div()
                .id(SharedString::from(format!("provider-{}", p.kind.as_str())))
                .flex()
                .flex_col()
                .gap_2()
                .items_center()
                .justify_between()
                .h_24()
                .p_4()
                .rounded(radius::md())
                .border_2()
                .border_color(if checked { color::primary() } else { color::muted() })
                .bg(color::card())
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .hover(|s| s.bg(color::secondary()))
                .on_click(cx.listener(move |this, _, window, cx| this.select(kind, window, cx)))
                .child(notification_icon(p.kind, px(p.icon_size)))
                .child(p.label)
        });
        div().grid().grid_cols(4).gap_4().w_full().children(tiles)
    }

    fn render_field(&self, f: &'static Field, cx: &Context<Self>) -> AnyElement {
        let id = f.key;
        match (f.kind, self.slots.get(f.key)) {
            (Kind::Text | Kind::Password | Kind::Number { .. }, Some(Slot::Input(state))) => form::item()
                .when(f.half, |el| el.flex_1())
                .child(form::label(f.label))
                .child(form::text_input(state))
                .when_some(f.description, |el, d| el.child(form::description(d)))
                .when_some(self.error(f.key), |el, e| el.child(form::message(e)))
                .into_any_element(),
            (Kind::Switch, Some(Slot::Switch(on))) => form::switch_row(
                SharedString::from(format!("field-{id}")),
                f.label,
                f.description.unwrap_or_default(),
                *on,
                false,
                cx.listener(move |this, _, _, cx| {
                    if let Some(Slot::Switch(on)) = this.slots.get_mut(id) {
                        *on = !*on;
                    }
                    cx.notify();
                }),
            )
            .into_any_element(),
            (Kind::Emails, Some(Slot::Emails(inputs))) => {
                let rows = inputs.iter().enumerate().map(|(i, state)| {
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .w_full()
                        .child(
                            form::item()
                                .flex_1()
                                .child(form::text_input(state))
                                .when_some(self.error(&format!("{id}.{i}")), |el, e| el.child(form::message(e))),
                        )
                        .child(
                            Button::new((SharedString::from(format!("{id}-remove")), i))
                                .variant(Variant::Outline)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(Slot::Emails(inputs)) = this.slots.get_mut(id)
                                        && i < inputs.len()
                                    {
                                        inputs.remove(i);
                                    }
                                    cx.notify();
                                }))
                                .child("Remove"),
                        )
                });
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .pt_2()
                            .child(form::label(f.label))
                            .children(rows)
                            .when_some(self.error(f.key), |el, e| el.child(form::message(e))),
                    )
                    .child(
                        Button::new(SharedString::from(format!("{id}-add")))
                            .variant(Variant::Outline)
                            .full_width()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let state = this.input(f.placeholder, false, window, cx);
                                if let Some(Slot::Emails(inputs)) = this.slots.get_mut(id) {
                                    inputs.push(state);
                                }
                                cx.notify();
                            }))
                            .child("Add"),
                    )
                    .into_any_element()
            }
            (Kind::Headers, Some(Slot::Headers(pairs))) => {
                let rows = pairs.iter().enumerate().map(|(i, (key, value))| {
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .p_2()
                        .rounded(radius::md())
                        .border_1()
                        .border_color(color::border())
                        .bg(color::alpha(color::muted(), 0.5))
                        // `flex-1` / `flex-2`
                        .child(div().w(relative(1. / 3.)).child(form::text_input(key)))
                        .child(div().flex_1().child(form::text_input(value)))
                        .child(
                            Button::new((SharedString::from(format!("{id}-remove")), i))
                                .variant(Variant::Ghost)
                                .size(Size::Sm)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(Slot::Headers(pairs)) = this.slots.get_mut(id)
                                        && i < pairs.len()
                                    {
                                        pairs.remove(i);
                                    }
                                    cx.notify();
                                }))
                                .child(trash_2().text_color(color::red_500())),
                        )
                });
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(form::label(f.label))
                            .when_some(f.description, |el, d| el.child(form::description(d))),
                    )
                    .child(div().flex().flex_col().gap_2().children(rows))
                    .child(
                        Button::new(SharedString::from(format!("{id}-add")))
                            .variant(Variant::Outline)
                            .size(Size::Sm)
                            .full_width()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let key = this.input("Key", false, window, cx);
                                let value = this.input("Value", false, window, cx);
                                if let Some(Slot::Headers(pairs)) = this.slots.get_mut(id) {
                                    pairs.push((key, value));
                                }
                                cx.notify();
                            }))
                            .child(icon(Lucide::Plus))
                            .child("Add header"),
                    )
                    .into_any_element()
            }
            _ => div().into_any_element(),
        }
    }

    /// Os campos do provedor; os `half` seguidos comparten fila.
    fn render_fields(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let fields = self.visible_fields(cx);
        let mut out = Vec::new();
        let mut i = 0;
        while i < fields.len() {
            let f = fields[i];
            if f.half && fields.get(i + 1).is_some_and(|next| next.half) {
                out.push(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .w_full()
                        .child(self.render_field(f, cx))
                        .child(self.render_field(fields[i + 1], cx))
                        .into_any_element(),
                );
                i += 2;
            } else {
                out.push(self.render_field(f, cx));
                i += 1;
            }
        }
        out
    }

    fn render_events(&self, cx: &Context<Self>) -> Div {
        let is_cloud = session::session(cx).read(cx).is_cloud;
        let rows = EVENTS
            .iter()
            .enumerate()
            .filter(|(_, (.., scope, _))| match scope {
                Scope::All => true,
                Scope::SelfHosted => !is_cloud,
                Scope::Cloud => is_cloud,
            })
            .map(|(i, (title, desc, _, get))| {
                let mut events = self.events;
                let checked = *get(&mut events);
                let get = *get;
                form::switch_row(
                    ("event", i),
                    *title,
                    *desc,
                    checked,
                    false,
                    cx.listener(move |this, _, _, cx| {
                        let value = get(&mut this.events);
                        *value = !*value;
                        cx.notify();
                    }),
                )
            });
        div().grid().grid_cols(2).gap_4().children(rows)
    }
}

/// `FormLabel className="text-lg font-semibold leading-none tracking-tight"`
fn section_title(text: &'static str) -> Div {
    div().text_lg().font_weight(FontWeight::SEMIBOLD).line_height(rems(1.)).child(text)
}

impl Render for HandleNotifications {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editing = self.notification_id.is_some();
        let mutation_error = self
            .mutation_error
            .as_ref()
            .filter(|(kind, _)| *kind == self.kind)
            .map(|(_, e)| e.clone());

        let form = div()
            .flex()
            .flex_col()
            .gap_8()
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(form::label("Select a provider").text_color(color::muted_foreground()))
                    .child(self.render_providers(cx))
                    .when_some(mutation_error, |el, e| el.child(alert_block(AlertType::Error, e))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(section_title("Fill the next fields."))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                form::item()
                                    .child(form::label("Name"))
                                    .child(form::text_input(&self.name))
                                    .when_some(self.error("name"), |el, e| el.child(form::message(e))),
                            )
                            .children(self.render_fields(cx)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(section_title("Select the actions."))
                    .child(self.render_events(cx)),
            );

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .id("notification-form-scroll")
                    .max_h(window.viewport_size().height * 0.7)
                    .overflow_y_scroll()
                    .pr_2()
                    .child(form),
            )
            // DialogFooter: `flex-row gap-2 justify-between`
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .justify_between()
                    .w_full()
                    .child(
                        Button::new("test-notification")
                            .variant(Variant::Secondary)
                            .loading(self.testing)
                            .on_click(cx.listener(|this, _, window, cx| this.test(window, cx)))
                            .child("Test Notification"),
                    )
                    .child(
                        Button::new("submit-notification")
                            .loading(self.submitting)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .child(if editing { "Update" } else { "Create" }),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{NOTIFICATIONS_MAP, is_email, parse_number};

    #[test]
    fn every_type_has_one_entry() {
        for p in NOTIFICATIONS_MAP {
            assert_eq!(NOTIFICATIONS_MAP.iter().filter(|q| q.kind == p.kind).count(), 1);
        }
        assert_eq!(NOTIFICATIONS_MAP.len(), 12);
    }

    #[test]
    fn email_and_numbers_like_zod() {
        assert!(is_email("a@b.co"));
        assert!(!is_email("a@b"));
        assert!(!is_email("ab.co"));
        assert!(!is_email("a b@c.de"));
        assert_eq!(parse_number("587", 1, 65535), Ok(587));
        assert!(parse_number("0", 1, 65535).is_err());
        assert_eq!(parse_number("-2", -2, 2), Ok(-2));
        assert!(parse_number("11", 1, 10).is_err());
        assert!(parse_number("x", 1, 10).is_err());
    }
}
