//! ≈ `components/dashboard/settings/servers/setup-monitoring.tsx`: configuración do servizo
//! de métricas (Dokploy Cloud). `server_id = None`: o servidor de Dokploy (`admin.setupMonitoring`).

use std::collections::{BTreeSet, HashMap};

use dokploy_api::routers::{admin, server, settings};
use dokploy_api::schema::server::MetricsConfig;
use gpui_kit::component::input::{InputEvent, InputState};
use serde_json::Value;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::ui::{self, fetch};
use crate::components::dashboard::application::form::{self, ComboOption, Combobox, ComboboxEvent};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::color;
use crate::utils::api;

/// `generateToken`: 64 bytes aleatorios en hexadecimal.
pub fn generate_token() -> String {
    let mut bytes = [0u8; 64];
    if getrandom::fill(&mut bytes).is_err() {
        return String::new();
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Field {
    ServerRefreshRate,
    ContainerRefreshRate,
    CronJob,
    RetentionDays,
    Port,
    Cpu,
    Memory,
}

pub struct SetupMonitoring {
    server_id: Option<String>,
    server_refresh_rate: Entity<InputState>,
    container_refresh_rate: Entity<InputState>,
    cron_job: Entity<InputState>,
    retention_days: Entity<InputState>,
    port: Entity<InputState>,
    cpu: Entity<InputState>,
    memory: Entity<InputState>,
    token: Entity<InputState>,
    url_callback: Entity<InputState>,
    include: Vec<String>,
    exclude: Vec<String>,
    include_picker: Entity<Combobox>,
    exclude_picker: Entity<Combobox>,
    /// `appName` dos servizos (deste servidor, se hai `serverId`).
    services: Vec<String>,
    errors: HashMap<Field, &'static str>,
    submitting: bool,
    _subs: Vec<Subscription>,
}

impl SetupMonitoring {
    pub fn new(server_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let url = api::base_url(cx).trim_end_matches('/').to_string();
        let callback = format!("{url}/api/trpc/notification.receiveNotification");
        let field = |placeholder: &str, value: &str, window: &mut Window, cx: &mut Context<Self>| {
            let state = form::input_state(placeholder, window, cx);
            form::set_input(&state, value.to_string(), window, cx);
            state
        };
        let server_refresh_rate = field("10", "20", window, cx);
        let container_refresh_rate = field("10", "20", window, cx);
        let cron_job = field("0 0 * * *", "", window, cx);
        let retention_days = field("", "7", window, cx);
        let port = field("4500", "4500", window, cx);
        let cpu = field("", "0", window, cx);
        let memory = field("", "0", window, cx);
        let token = cx.new(|cx| InputState::new(window, cx).placeholder("Enter your metrics token").masked(true));
        let url_callback = field("https://your-callback-url.com", &callback, window, cx);
        let include_picker = cx.new(|cx| {
            let mut c = Combobox::new("Search service...", "No service found.", window, cx);
            c.set_trigger("Add Service", cx);
            c
        });
        let exclude_picker = cx.new(|cx| {
            let mut c = Combobox::new("Search service...", "No service found.", window, cx);
            c.set_trigger("Add Service", cx);
            c
        });
        let subs = vec![
            cx.subscribe(&include_picker, |this, _, ev: &ComboboxEvent, cx| {
                let ComboboxEvent::Select(v) = ev;
                this.include.push(v.to_string());
                this.sync_pickers(cx);
            }),
            cx.subscribe(&exclude_picker, |this, _, ev: &ComboboxEvent, cx| {
                let ComboboxEvent::Select(v) = ev;
                this.exclude.push(v.to_string());
                this.sync_pickers(cx);
            }),
            cx.subscribe(&token, |_, _, _: &InputEvent, cx| cx.notify()),
        ];

        // Datos: `server.one` ou `settings.getWebServerSettings`.
        let id = server_id.clone();
        let request = api::call(cx, move |c| async move {
            match id {
                Some(id) => server::one(&c, &id).await.map(|s| Some(s.metrics_config)),
                None => settings::get_web_server_settings(&c)
                    .await
                    .map(|s| s.and_then(|s| s.metrics_config)),
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Some(config)) = request.await {
                this.update_in(cx, |this, window, cx| this.reset(config, &callback, window, cx)).ok();
            }
        })
        .detach();

        // `project.allForPermissions` + `extractServices`
        let filter = server_id.clone();
        // (a lista tipada de `project.all` non leva `appName` nin `serverId`: lese como JSON)
        fetch(cx, |c| async move { c.query::<Vec<Value>>("project.all").await }, move |this: &mut Self, r, cx| {
            let mut set = BTreeSet::new();
            let mut ordered = Vec::new();
            let lists = ["applications", "compose", "postgres", "mysql", "mariadb", "mongo", "redis", "libsql"];
            for p in r.unwrap_or_default() {
                for env in p["environments"].as_array().into_iter().flatten() {
                    for s in lists.iter().filter_map(|l| env[*l].as_array()).flatten() {
                        if filter.is_some() && s["serverId"].as_str() != filter.as_deref() {
                            continue;
                        }
                        let Some(app_name) = s["appName"].as_str() else { continue };
                        if set.insert(app_name.to_string()) {
                            ordered.push(app_name.to_string());
                        }
                    }
                }
            }
            this.services = ordered;
            this.sync_pickers(cx);
        });

        Self {
            server_id,
            server_refresh_rate,
            container_refresh_rate,
            cron_job,
            retention_days,
            port,
            cpu,
            memory,
            token,
            url_callback,
            include: Vec::new(),
            exclude: Vec::new(),
            include_picker,
            exclude_picker,
            services: Vec::new(),
            errors: HashMap::new(),
            submitting: false,
            _subs: subs,
        }
    }

    /// `form.reset(...)` cos valores gardados (e os de por defecto onde faltan).
    fn reset(&mut self, config: MetricsConfig, callback: &str, window: &mut Window, cx: &mut Context<Self>) {
        let s = &config.server;
        let num = |n: f64| if n.fract() == 0. { format!("{n:.0}") } else { n.to_string() };
        form::set_input(&self.server_refresh_rate, num(s.refresh_rate), window, cx);
        form::set_input(&self.port, num(s.port), window, cx);
        let token = if s.token.is_empty() { generate_token() } else { s.token.clone() };
        form::set_input(&self.token, token, window, cx);
        let url = if s.url_callback.is_empty() { callback.to_string() } else { s.url_callback.clone() };
        form::set_input(&self.url_callback, url, window, cx);
        let retention = if s.retention_days == 0. { 5. } else { s.retention_days };
        form::set_input(&self.retention_days, num(retention), window, cx);
        form::set_input(&self.cpu, num(s.thresholds.cpu), window, cx);
        form::set_input(&self.memory, num(s.thresholds.memory), window, cx);
        let cron = if s.cron_job.is_empty() { "0 0 * * *".to_string() } else { s.cron_job.clone() };
        form::set_input(&self.cron_job, cron, window, cx);
        form::set_input(&self.container_refresh_rate, num(config.containers.refresh_rate), window, cx);
        self.include = config.containers.services.include.clone();
        self.exclude = config.containers.services.exclude.clone();
        self.sync_pickers(cx);
    }

    /// `availableServices` / `availableServicesToExclude` (este engade `*`).
    fn sync_pickers(&mut self, cx: &mut Context<Self>) {
        let free: Vec<String> = self
            .services
            .iter()
            .filter(|s| !self.include.contains(s) && !self.exclude.contains(s))
            .cloned()
            .collect();
        let to_option = |s: &String| ComboOption {
            value: s.clone().into(),
            label: s.clone().into(),
            detail: None,
        };
        let include: Vec<ComboOption> = free.iter().map(to_option).collect();
        let mut exclude: Vec<ComboOption> = free.iter().map(to_option).collect();
        if !self.exclude.iter().any(|s| s == "*") {
            exclude.push(to_option(&"*".to_string()));
        }
        self.include_picker.update(cx, |c, cx| c.set_options(include, cx));
        self.exclude_picker.update(cx, |c, cx| c.set_options(exclude, cx));
        cx.notify();
    }

    fn number(&mut self, field: Field, state: &Entity<InputState>, min: f64, message: &'static str, cx: &App) -> f64 {
        match form::input_value(state, cx).parse::<f64>() {
            Ok(n) if n >= min => n,
            _ => {
                self.errors.insert(field, message);
                0.
            }
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.submitting {
            return;
        }
        self.errors.clear();
        let mut config = MetricsConfig::default();
        let srv = self.server_refresh_rate.clone();
        config.server.refresh_rate = self.number(Field::ServerRefreshRate, &srv, 2., "Server Refresh Rate is required", cx);
        let crr = self.container_refresh_rate.clone();
        config.containers.refresh_rate =
            self.number(Field::ContainerRefreshRate, &crr, 2., "Container Refresh Rate is required", cx);
        let port = self.port.clone();
        config.server.port = self.number(Field::Port, &port, 1., "Port is required", cx);
        let rd = self.retention_days.clone();
        config.server.retention_days = self.number(Field::RetentionDays, &rd, 1., "Retention days must be at least 1", cx);
        let cpu = self.cpu.clone();
        config.server.thresholds.cpu = self.number(Field::Cpu, &cpu, 0., "Number must be greater than or equal to 0", cx);
        let memory = self.memory.clone();
        config.server.thresholds.memory =
            self.number(Field::Memory, &memory, 0., "Number must be greater than or equal to 0", cx);
        config.server.cron_job = form::input_value(&self.cron_job, cx);
        if config.server.cron_job.is_empty() {
            self.errors.insert(Field::CronJob, "Cron Job is required");
        }
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }
        config.server.token = self.token.read(cx).value().to_string();
        config.server.url_callback = form::input_value(&self.url_callback, cx);
        config.containers.services.include = self.include.clone();
        config.containers.services.exclude = self.exclude.clone();

        self.submitting = true;
        let id = self.server_id.clone();
        fetch(
            cx,
            move |c| async move {
                match id {
                    Some(id) => server::setup_monitoring(&c, &id, &config).await,
                    None => admin::setup_monitoring(&c, &config).await,
                }
            },
            |this: &mut Self, r, cx| {
                this.submitting = false;
                match r {
                    Ok(()) => sonner::success("Server updated successfully", None, cx),
                    Err(_) => sonner::error("Error updating the server", cx),
                };
            },
        );
        cx.notify();
    }

    fn field(&self, field: Field, title: &'static str, state: &Entity<InputState>, desc: &'static str) -> Div {
        form::item()
            .child(form::label(title))
            .child(form::text_input(state))
            .child(form::description(desc))
            .when_some(self.errors.get(&field).copied(), |el, e| el.child(form::message(e)))
    }

    /// Selector "Add Service" e as badges con `×` para quitar.
    fn services_field(&self, include: bool, cx: &mut Context<Self>) -> Div {
        let (title, items, picker, desc) = if include {
            ("Include Services", &self.include, &self.include_picker, "Services to monitor.")
        } else {
            ("Exclude Services", &self.exclude, &self.exclude_picker, "Services to exclude from monitoring")
        };
        let empty = if include {
            !self.services.iter().any(|s| !self.include.contains(s) && !self.exclude.contains(s))
        } else {
            false
        };
        form::item()
            .child(form::label(title))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(div().w(px(300.)).child(picker.clone()))
                    .when(empty, |el| {
                        el.child(div().text_sm().text_color(color::muted_foreground()).child("No services available."))
                    })
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .children(items.iter().enumerate().map(|(i, service)| {
                                badge(BadgeVariant::Secondary, service.clone()).gap_2().child(
                                    div()
                                        .id((SharedString::from(format!("remove-{title}")), i))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let list = if include { &mut this.include } else { &mut this.exclude };
                                            if i < list.len() {
                                                list.remove(i);
                                            }
                                            this.sync_pickers(cx);
                                        }))
                                        .child("×"),
                                )
                            }))
                            .child(form::description(desc)),
                    ),
            )
    }
}

impl Render for SetupMonitoring {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let token_field = form::item()
            .child(form::label("Metrics Token"))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().flex_1().child(form::text_input(&self.token).mask_toggle()))
                    .child(
                        ui::with_tooltip(
                            "generate-token-tip",
                            "Generate new token",
                            Button::new("generate-token")
                                .variant(Variant::Outline)
                                .size(Size::Icon)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    form::set_input(&this.token, generate_token(), window, cx);
                                    sonner::success("Token generated successfully", None, cx);
                                }))
                                .child(icon(Lucide::RefreshCw)),
                        ),
                    ),
            )
            .child(form::description("Token for authenticating metrics requests"));

        div()
            .flex()
            .flex_col()
            .child(
                card::card_header()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xl()
                            .font_weight(FontWeight::MEDIUM)
                            .child(icon(Lucide::LayoutDashboard).size_6().text_color(color::muted_foreground()))
                            .child("Monitoring"),
                    )
                    .child(card::description(
                        "Monitor your servers and containers in realtime with notifications when they reach their thresholds.",
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .px_6()
                    .py_6()
                    .border_t_1()
                    .border_color(color::border())
                    .child(alert_block(
                        AlertType::Info,
                        "Using a lower refresh rate will make your CPU and memory usage higher, we recommend 30-60 seconds",
                    ))
                    .child(self.field(
                        Field::ServerRefreshRate,
                        "Server Refresh Rate",
                        &self.server_refresh_rate,
                        "Please set the refresh rate for the server in seconds",
                    ))
                    .child(self.field(
                        Field::ContainerRefreshRate,
                        "Container Refresh Rate",
                        &self.container_refresh_rate,
                        "Please set the refresh rate for the containers in seconds",
                    ))
                    .child(self.field(Field::CronJob, "Cron Job", &self.cron_job, "Cron job for cleaning up metrics"))
                    .child(self.field(
                        Field::RetentionDays,
                        "Server Retention Days",
                        &self.retention_days,
                        "Number of days to retain server metrics data",
                    ))
                    .child(self.field(Field::Port, "Port", &self.port, "Please set the port for the metrics server"))
                    .child(self.services_field(true, cx))
                    .child(self.services_field(false, cx))
                    .child(self.field(
                        Field::Cpu,
                        "CPU Threshold (%)",
                        &self.cpu,
                        "Alert when CPU usage exceeds this percentage",
                    ))
                    .child(self.field(
                        Field::Memory,
                        "Memory Threshold (%)",
                        &self.memory,
                        "Alert when memory usage exceeds this percentage",
                    ))
                    .child(token_field)
                    .child(
                        form::item()
                            .child(form::label("Metrics Callback URL"))
                            .child(form::text_input(&self.url_callback))
                            .child(form::description("URL where metrics will be sent")),
                    )
                    .child(
                        div().flex().items_center().justify_end().gap_2().child(
                            Button::new("save-monitoring")
                                .loading(self.submitting)
                                .on_click(cx.listener(|this, _, _, cx| this.submit(cx)))
                                .child("Save changes"),
                        ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn token_is_128_hex_chars() {
        let token = super::generate_token();
        assert_eq!(token.len(), 128);
        assert!(token.chars().all(|c| c.is_ascii_hexdigit()));
    }
}
