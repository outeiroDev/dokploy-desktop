//! ≈ `components/dashboard/settings/dns/dns-record-panel.tsx`: panel lateral para crear
//! ou editar un rexistro DNS (tipo, nome, valor, proxy de Cloudflare e TTL).
//!
//! En Dokploy vai cun `key={editing?.id ?? "new"}`: aquí `ShowDnsRecords` crea un panel
//! novo cada vez que se abre. Avisa ao pai con `PanelEvent`.

use std::sync::LazyLock;

use dokploy_api::routers::{dns_provider, server, settings};
use dokploy_api::schema::dns_provider::{
    DNS_RECORD_TYPES, DnsRecord, DnsRecordInput, PROXIABLE_DNS_RECORD_TYPES,
};
use gpui_kit::component::input::{InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use regex::Regex;

use crate::components::dashboard::project::form::error_message;
use crate::components::dashboard::settings::servers::ui::fetch;
use crate::components::dashboard::shared::{form, select_field};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::api;

/// Laranxa de Cloudflare (`text-[#f6821f]`).
pub fn cloudflare_orange() -> Hsla {
    rgb(0xf6821f).into()
}

/// `valueFields[type]`: `(label, placeholder, hint)`.
pub fn value_field(kind: &str) -> (&'static str, &'static str, Option<&'static str>) {
    match kind {
        "AAAA" => ("IPv6 address", "2001:db8::1", None),
        "CNAME" => ("Target", "app.example.com", None),
        "MX" => (
            "Mail server",
            "10 mail.example.com",
            Some("Start with the priority, then the mail server."),
        ),
        "TXT" => ("Value", "v=spf1 include:_spf.example.com ~all", None),
        "NS" => ("Nameserver", "ns1.example.com", None),
        "SRV" => (
            "Target",
            "1 10 5269 talk.example.com",
            Some("Priority, weight, port, then target."),
        ),
        "CAA" => ("Value", "0 issue \"letsencrypt.org\"", Some("Flags, tag, then the quoted value.")),
        "PTR" => ("Target", "host.example.com", None),
        _ => ("IPv4 address", "203.0.113.10", None),
    }
}

static SRV: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+\s+\d+\s+\d+\s+\S+$").expect("regex"));
static CAA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+\s+\S+\s+.+$").expect("regex"));

/// Erros de `DnsRecordSchema` (`name`, `content`).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct RecordErrors {
    pub name: Option<String>,
    pub content: Option<String>,
}

impl RecordErrors {
    fn is_empty(&self) -> bool {
        self.name.is_none() && self.content.is_none()
    }
}

/// `DnsRecordSchema` co seu `superRefine` (os valores `SRV`/`CAA` van estruturados, un por liña).
pub fn validate_record(kind: &str, name: &str, content: &str) -> RecordErrors {
    let mut errors = RecordErrors::default();
    if name.is_empty() {
        errors.name = Some("Name is required".into());
    }
    let values: Vec<&str> = content.split('\n').map(str::trim).filter(|v| !v.is_empty()).collect();
    if values.is_empty() {
        errors.content = Some("Content is required".into());
    } else {
        let pattern = match kind {
            "SRV" => Some(&*SRV),
            "CAA" => Some(&*CAA),
            _ => None,
        };
        if let Some(p) = pattern
            && !values.iter().all(|v| p.is_match(v))
        {
            errors.content = Some(format!("Expected {}", value_field(kind).1));
        }
    }
    errors
}

/// `ipSuggestions`: o servidor de Dokploy (`publicIp || getIp`) e os remotos, sen IP
/// baleira nin repetida.
pub fn ip_suggestions(panel_ip: Option<String>, servers: &[(String, String)]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let all = panel_ip
        .filter(|ip| !ip.is_empty())
        .map(|ip| (ip, "This Dokploy server".to_string()))
        .into_iter()
        .chain(servers.iter().cloned());
    for (ip, label) in all {
        if !ip.is_empty() && !out.iter().any(|(i, _)| *i == ip) {
            out.push((ip, label));
        }
    }
    out
}

/// O payload de `onSubmit`: `@` é a raíz da zona, o TTL só sen proxy e `proxied` só se
/// o provedor o admite.
pub fn build_input(
    kind: &str,
    name: &str,
    content: &str,
    ttl: &str,
    proxied: bool,
    can_proxy: bool,
    zone_name: &str,
) -> DnsRecordInput {
    let name = if name.trim() == "@" { zone_name.to_string() } else { name.to_string() };
    let is_proxied = can_proxy && proxied;
    DnsRecordInput {
        kind: kind.to_string(),
        name,
        content: content.to_string(),
        ttl: if is_proxied { None } else { ttl.trim().parse().ok() },
        proxied: can_proxy.then_some(proxied),
    }
}

pub enum PanelEvent {
    /// `onClose()`
    Close,
    /// Creado ou actualizado: o pai volve cargar os rexistros (e pecha o panel).
    Saved,
}

impl EventEmitter<PanelEvent> for DnsRecordPanel {}

pub struct DnsRecordPanel {
    dns_provider_id: String,
    zone_id: String,
    zone_name: String,
    record_id: Option<String>,
    /// `provider?.providerType` (`dnsProvider.one`).
    provider_type: Option<String>,
    suggestions: Vec<(String, String)>,
    kind: Entity<select_field::State>,
    name: Entity<InputState>,
    fill_from_server: Entity<select_field::State>,
    content: Entity<InputState>,
    /// Route53 garda varios valores nun mesmo record set: un por liña.
    content_lines: Entity<TextareaState>,
    ttl: Entity<InputState>,
    /// Último TTL válido (`<Input type="number">` só deixa escribir números).
    ttl_value: String,
    proxied: bool,
    errors: RecordErrors,
    error: Option<SharedString>,
    pending: bool,
    _subs: Vec<Subscription>,
}

impl DnsRecordPanel {
    pub fn new(
        dns_provider_id: String,
        zone_id: String,
        zone_name: String,
        record: Option<DnsRecord>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let initial_kind = record
            .as_ref()
            .map(|r| r.kind.as_str())
            .filter(|k| DNS_RECORD_TYPES.contains(k))
            .unwrap_or("A")
            .to_string();
        let placeholder = value_field(&initial_kind).1;
        let kind = select_field::state(&initial_kind, DNS_RECORD_TYPES.map(|t| (t, t)), window, cx);
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("app.example.com"));
        let fill_from_server = select_field::state("", Vec::<(String, String)>::new(), window, cx);
        let content = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let content_lines = cx.new(|cx| TextareaState::new(window, cx).placeholder(placeholder).rows(2));
        let ttl = cx.new(|cx| InputState::new(window, cx).placeholder("Auto"));

        let ttl_value = record
            .as_ref()
            .filter(|r| r.ttl != 0 && r.ttl != 1)
            .map(|r| r.ttl.to_string())
            .unwrap_or_default();
        if let Some(r) = &record {
            let (n, c, t) = (r.name.clone(), r.content.clone(), ttl_value.clone());
            name.update(cx, |s, cx| s.set_value(n, window, cx));
            let c2 = c.clone();
            content.update(cx, |s, cx| s.set_value(c, window, cx));
            content_lines.update(cx, |s, cx| s.set_value(c2, window, cx));
            ttl.update(cx, |s, cx| s.set_value(t, window, cx));
        }

        let subs = vec![
            // `form.watch("type")`: cambia etiqueta e placeholder do valor.
            cx.subscribe_in(&kind, window, |this, _, _: &select_field::Event, window, cx| {
                let placeholder = value_field(&select_field::value(&this.kind, cx)).1;
                this.content.update(cx, |s, cx| s.set_placeholder(placeholder, window, cx));
                this.content_lines.update(cx, |s, cx| s.set_placeholder(placeholder, window, cx));
                cx.notify();
            }),
            // `form.setValue("content", ip, { shouldValidate: true })`
            cx.subscribe_in(&fill_from_server, window, |this, _, e: &select_field::Event, window, cx| {
                let select_field::Event::Confirm(Some(ip)) = e else { return };
                let ip = ip.clone();
                let ip2 = ip.clone();
                this.content.update(cx, |s, cx| s.set_value(ip, window, cx));
                this.content_lines.update(cx, |s, cx| s.set_value(ip2, window, cx));
                let kind = select_field::value(&this.kind, cx);
                this.errors.content = validate_record(&kind, "x", &this.content_value(cx)).content;
                cx.notify();
            }),
            cx.subscribe_in(&ttl, window, |this, state, e: &InputEvent, window, cx| {
                if !matches!(e, InputEvent::Change) {
                    return;
                }
                let value = state.read(cx).value().to_string();
                if value.chars().all(|c| c.is_ascii_digit()) {
                    this.ttl_value = value;
                } else {
                    let previous = this.ttl_value.clone();
                    state.update(cx, |s, cx| s.set_value(previous, window, cx));
                }
            }),
        ];

        let id = dns_provider_id.clone();
        fetch(cx, move |c| async move { dns_provider::one(&c, &id).await }, |this: &mut Self, r, _| {
            this.provider_type = r.ok().map(|p| p.provider_type);
        });
        // `server.all` + `server.publicIp` + `settings.getIp`
        let suggestions = api::call(cx, |c| async move {
            let servers = server::all(&c).await.unwrap_or_default();
            let public_ip = server::public_ip(&c).await.unwrap_or_default();
            let panel_ip = if public_ip.is_empty() { settings::get_ip(&c).await.unwrap_or_default() } else { public_ip };
            Ok(ip_suggestions(
                Some(panel_ip),
                &servers.into_iter().map(|s| (s.ip_address, s.name)).collect::<Vec<_>>(),
            ))
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(list) = suggestions.await {
                this.update_in(cx, |this, window, cx| {
                    let options: Vec<(String, String)> =
                        list.iter().map(|(ip, label)| (ip.clone(), format!("{label}  {ip}"))).collect();
                    select_field::set_options(&this.fill_from_server, options, window, cx);
                    this.suggestions = list;
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();

        Self {
            dns_provider_id,
            zone_id,
            zone_name,
            record_id: record.as_ref().map(|r| r.id.clone()),
            provider_type: None,
            suggestions: Vec::new(),
            kind,
            name,
            fill_from_server,
            content,
            content_lines,
            ttl,
            ttl_value,
            proxied: record.and_then(|r| r.proxied).unwrap_or(false),
            errors: RecordErrors::default(),
            error: None,
            pending: false,
            _subs: subs,
        }
    }

    pub fn record_id(&self) -> Option<&str> {
        self.record_id.as_deref()
    }

    fn supports_multiple_values(&self) -> bool {
        self.provider_type.as_deref() == Some("route53")
    }

    fn can_proxy(&self, kind: &str) -> bool {
        self.provider_type.as_deref() == Some("cloudflare") && PROXIABLE_DNS_RECORD_TYPES.contains(&kind)
    }

    fn content_value(&self, cx: &App) -> String {
        if self.supports_multiple_values() {
            self.content_lines.read(cx).value().to_string()
        } else {
            self.content.read(cx).value().to_string()
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let kind = select_field::value(&self.kind, cx);
        let name = self.name.read(cx).value().to_string();
        let content = self.content_value(cx);
        self.errors = validate_record(&kind, &name, &content);
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }
        let can_proxy = self.can_proxy(&kind);
        let input = build_input(&kind, &name, &content, &self.ttl_value, self.proxied, can_proxy, &self.zone_name);
        self.pending = true;
        self.error = None;
        let (provider, zone, record_id) = (self.dns_provider_id.clone(), self.zone_id.clone(), self.record_id.clone());
        let editing = record_id.is_some();
        let request = api::call(cx, move |c| async move {
            match record_id {
                Some(id) => dns_provider::update_record(&c, &provider, &zone, &id, &input).await,
                None => dns_provider::create_record(&c, &provider, &zone, &input).await,
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, _, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success(if editing { "Record updated" } else { "Record created" }, None, cx);
                        cx.emit(PanelEvent::Saved);
                    }
                    // `.catch(() => {})`: só o `AlertBlock`.
                    Err(err) => this.error = Some(error_message(&err).into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Os dous botóns "DNS only" / "Proxied" (`fieldset grid grid-cols-2`).
    fn proxy_toggle(&self, cx: &mut Context<Self>) -> Div {
        let option = |id: &'static str, value: bool, glyph: Lucide, text: &'static str, cx: &mut Context<Self>| {
            let active = self.proxied == value;
            let fg = match (active, value) {
                (true, true) => cloudflare_orange(),
                (true, false) => color::foreground(),
                _ => color::muted_foreground(),
            };
            div()
                .id(id)
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .gap_1p5()
                .h_8()
                .rounded(radius::md())
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(fg)
                .cursor_pointer()
                .when(active, |el| {
                    el.bg(color::background())
                        .shadow_sm()
                        .border_1()
                        .border_color(color::alpha(color::foreground(), 0.1))
                })
                .when(!active, |el| el.hover(|s| s.text_color(color::foreground())))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.proxied = value;
                    cx.notify();
                }))
                .child(icon(glyph).size_3p5())
                .child(text)
        };
        div()
            .flex()
            .gap_0()
            .p_1()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .bg(color::alpha(color::muted(), 0.4))
            .child(option("proxy-off", false, Lucide::CloudOff, "DNS only", cx))
            .child(option("proxy-on", true, Lucide::Cloud, "Proxied", cx))
    }
}

impl Render for DnsRecordPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kind = select_field::value(&self.kind, cx);
        let (value_label, _, hint) = value_field(&kind);
        let can_proxy = self.can_proxy(&kind);
        let multiple = self.supports_multiple_values();
        let automatic_ttl = can_proxy && self.proxied;
        let content_desc: Option<String> = (multiple || hint.is_some()).then(|| {
            [hint, multiple.then_some("One value per line: every line belongs to the same record set.")]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" ")
        });
        let editing = self.record_id.is_some();

        let content_control = if multiple {
            Textarea::new(&self.content_lines)
                .min_h(px(60.))
                .rounded(radius::lg())
                .border_color(color::input())
                .bg(color::alpha(color::input(), 0.3))
                .font_family("monospace")
                .text_xs()
                .into_any_element()
        } else {
            form::input(&self.content).into_any_element()
        };

        // `flex flex-col gap-4 rounded-lg border bg-muted/30 p-4`
        div()
            .flex()
            .flex_col()
            .gap_4()
            .p_4()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .bg(color::alpha(color::muted(), 0.3))
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(if editing { "Edit record" } else { "New record" }),
                            )
                            .child(div().text_xs().text_color(color::muted_foreground()).child(self.zone_name.clone())),
                    )
                    .child(
                        Button::new("close-dns-panel")
                            .variant(Variant::Ghost)
                            .size(Size::IconSm)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Close)))
                            .child(icon(Lucide::X)),
                    ),
            )
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(form::item(form::label("Type"), select_field::select(&self.kind, ""), None, None))
            .child(form::item(
                form::label("Name"),
                form::input(&self.name),
                Some("Use @ for the root domain."),
                self.errors.name.clone().map(SharedString::from),
            ))
            .when(kind == "A" && !self.suggestions.is_empty(), |el| {
                el.child(form::item(
                    form::label("Fill from server (optional)"),
                    select_field::select(&self.fill_from_server, "Select a server"),
                    None,
                    None,
                ))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(form::label(value_label))
                    .child(content_control)
                    .when_some(content_desc, |el, d| el.child(form::description(d)))
                    .when_some(self.errors.content.clone(), |el, e| el.child(form::message(e))),
            )
            .when(can_proxy, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(form::label("Proxy status"))
                        .child(self.proxy_toggle(cx))
                        .child(form::description(if self.proxied {
                            "Traffic runs through Cloudflare and the origin IP stays hidden."
                        } else {
                            "Cloudflare only answers the DNS query; traffic reaches the origin directly."
                        })),
                )
            })
            .child(form::item(
                form::label("TTL (optional)"),
                form::input(&self.ttl).disabled(automatic_ttl),
                automatic_ttl.then_some("Proxied records always use automatic TTL."),
                None,
            ))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("cancel-dns-record")
                            .variant(Variant::Ghost)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Close)))
                            .child("Cancel"),
                    )
                    .child(
                        Button::new("submit-dns-record")
                            .loading(self.pending)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .child(if editing { "Update" } else { "Create" }),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{build_input, ip_suggestions, validate_record};

    #[test]
    fn validation_like_zod() {
        let e = validate_record("A", "", "");
        assert_eq!(e.name.as_deref(), Some("Name is required"));
        assert_eq!(e.content.as_deref(), Some("Content is required"));
        assert_eq!(validate_record("TXT", "@", " \n ").content.as_deref(), Some("Content is required"));
        assert!(validate_record("A", "app", "203.0.113.10").content.is_none());
        assert!(validate_record("SRV", "_x", "1 10 5269 talk.example.com").content.is_none());
        assert_eq!(
            validate_record("SRV", "_x", "talk.example.com").content.as_deref(),
            Some("Expected 1 10 5269 talk.example.com")
        );
        assert!(validate_record("CAA", "@", "0 issue \"letsencrypt.org\"\n0 iodef \"mailto:a@b\"").content.is_none());
        assert!(validate_record("CAA", "@", "0 issue \"letsencrypt.org\"\nbad").content.is_some());
    }

    #[test]
    fn suggestions_dedupe() {
        let servers = vec![("1.1.1.1".into(), "a".into()), ("2.2.2.2".into(), "b".into()), ("".into(), "c".into())];
        let s = ip_suggestions(Some("1.1.1.1".into()), &servers);
        assert_eq!(
            s,
            vec![("1.1.1.1".to_string(), "This Dokploy server".to_string()), ("2.2.2.2".into(), "b".into())]
        );
        assert_eq!(ip_suggestions(None, &[]).len(), 0);
    }

    #[test]
    fn payload() {
        let i = build_input("A", "@", "1.1.1.1", "300", true, true, "example.com");
        assert_eq!((i.name.as_str(), i.ttl, i.proxied), ("example.com", None, Some(true)));
        let i = build_input("MX", "mail", "10 mx", "300", true, false, "example.com");
        assert_eq!((i.ttl, i.proxied), (Some(300), None));
        let i = build_input("A", "app", "1.1.1.1", "", false, true, "example.com");
        assert_eq!((i.ttl, i.proxied), (None, Some(false)));
    }
}
