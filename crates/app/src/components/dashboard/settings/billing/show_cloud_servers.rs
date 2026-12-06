//! ≈ `components/dashboard/settings/billing/show-cloud-servers.tsx` (`ShowCloudServers`):
//! os servidores de Dokploy Cloud (`cloudServer.*`) con encendido/apagado, firewall,
//! upgrade, reconexión e borrado.
//!
//! O checkout dun servidor novo (`cloudServer.purchase`) e o portal de Stripe ábrense no
//! navegador. As bandeiras de `country-flag-icons` son os emoji de bandeira do código de país.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use chrono::{Days, Local};
use dokploy_api::routers::proprietary::cloud_server;
use dokploy_api::routers::stripe;
use dokploy_api::schema::cloud_server::{CloudServer, DataCenter, Firewall, FirewallRule, Plan, UpgradePreview, VmInfo};
use dokploy_api::schema::overview::parse_date;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{format_money, nav};
use crate::components::dashboard::application::form;
use crate::components::dashboard::settings::servers::server_services_list::{ServerServices, ServicesEvent};
use crate::components::dashboard::settings::servers::ui::{self, dialog_header, spinner, with_tooltip};
use crate::components::dashboard::settings::shell;
use crate::components::dashboard::settings::web_server::terminal_modal;
use crate::components::dashboard::shared::select_field;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::dialog_action;
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon, trash_2};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::router::{self, Route, Settings};
use crate::utils::api;
use crate::utils::date::format_distance_to_now;

type OnChange = Rc<dyn Fn(&mut App)>;
type OnRemove = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// `UNPAID_GRACE_DAYS`
const UNPAID_GRACE_DAYS: u64 = 2;
/// `EXTRA_BANDWIDTH_PRICE`
const EXTRA_BANDWIDTH_PRICE: &str = "$0.03";
/// `CONTINENT_ORDER`
const CONTINENT_ORDER: [&str; 3] = ["Europe", "Americas", "Asia-Pacific"];
/// `IN_PROGRESS_STATUSES`
const IN_PROGRESS_STATUSES: [&str; 4] = ["provisioning", "configuring", "upgrading", "terminating"];
/// `ANYWHERE`
const ANYWHERE: [&str; 2] = ["0.0.0.0/0", "::/0"];
/// `FIREWALL_PRESETS`
const FIREWALL_PRESETS: [(&str, &str); 4] = [("PostgreSQL", "5432"), ("MySQL", "3306"), ("Redis", "6379"), ("MongoDB", "27017")];

/// `STATUS_MAP`: etiqueta, variante e se a icona xira (`Loader2`).
fn status_info(status: &str) -> (&'static str, BadgeVariant, Lucide, bool) {
    match status {
        "provisioning" => ("Provisioning", BadgeVariant::Secondary, Lucide::LoaderCircle, true),
        "configuring" => ("Installing Dokploy", BadgeVariant::Secondary, Lucide::LoaderCircle, true),
        "ready" => ("Ready", BadgeVariant::Default, Lucide::CircleCheck, false),
        "upgrading" => ("Upgrading", BadgeVariant::Secondary, Lucide::LoaderCircle, true),
        "suspended" => ("Payment failed", BadgeVariant::Destructive, Lucide::CircleAlert, false),
        "terminating" => ("Terminating", BadgeVariant::Secondary, Lucide::LoaderCircle, true),
        // `STATUS_MAP[s.status] ?? STATUS_MAP.error`
        _ => ("Error", BadgeVariant::Destructive, Lucide::CircleX, false),
    }
}

/// `formatPrice`: `$X.XX/mo`.
pub fn format_price(price_cents: i64) -> String {
    format!("${:.2}/mo", price_cents as f64 / 100.)
}

/// Emoji de bandeira do código ISO de país (en lugar dos SVG de `country-flag-icons`).
pub fn flag_emoji(country_code: &str) -> Option<String> {
    let code = country_code.to_ascii_uppercase();
    if code.len() != 2 || !code.chars().all(|c| c.is_ascii_uppercase()) {
        return None;
    }
    Some(code.chars().filter_map(|c| char::from_u32(0x1F1E6 + (c as u32 - 'A' as u32))).collect())
}

/// `isAnywhere`
pub fn is_anywhere(sources: &[String]) -> bool {
    sources.len() == 2 && ANYWHERE.iter().all(|a| sources.iter().any(|s| s == a))
}

/// `formatSources`
pub fn format_sources(sources: &[String]) -> String {
    if is_anywhere(sources) { "Anywhere".into() } else { sources.join(", ") }
}

/// `addRule`: a regra nova ou o erro do toast.
pub fn build_rule(protocol: &str, ports: &str, sources: &str) -> Result<FirewallRule, &'static str> {
    let parsed: Vec<String> = sources.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect();
    let sources = if parsed.is_empty() { ANYWHERE.iter().map(|s| s.to_string()).collect() } else { parsed };
    if protocol != "icmp" && ports.trim().is_empty() {
        return Err("Enter a port or a range, like 8080 or 8000-9000");
    }
    Ok(FirewallRule {
        protocol: protocol.to_string(),
        ports: (protocol != "icmp").then(|| ports.trim().to_string()),
        sources,
    })
}

/// `RegionLabel`
fn region_label(country_code: Option<&str>, name: &str) -> Div {
    div()
        .flex()
        .items_center()
        .gap_1p5()
        .when_some(country_code.and_then(flag_emoji), |el, f| el.child(f))
        .child(name.to_string())
}

/// `format(date, "MMM d, yyyy")`
fn format_day(date: chrono::DateTime<chrono::Utc>) -> String {
    date.with_timezone(&Local).format("%b %-d, %Y").to_string()
}

/// `ContactLink`
fn contact_link(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .underline()
        .cursor_pointer()
        .hover(|s| s.text_color(color::foreground()))
        .on_click(|_, _, cx| cx.open_url("https://dokploy.com/contact"))
        .child("Contact us")
}

/// `PlanSpecs`
fn plan_specs(plan: &Plan, id: impl Into<ElementId>) -> Div {
    let row = |glyph: Lucide, label: String| {
        div().flex().items_center().gap_1p5().child(icon(glyph).size_3p5().flex_shrink_0()).child(label)
    };
    let transfer = plan.transfer_tb;
    div()
        .flex()
        .flex_col()
        .gap_1()
        .text_xs()
        .text_color(color::muted_foreground())
        .child(row(Lucide::Cpu, format!("{} vCPU", plan.cpus)))
        .child(row(Lucide::MemoryStick, format!("{} GB RAM", plan.memory_gb)))
        .child(row(Lucide::HardDrive, format!("{} GB NVMe", plan.storage_gb)))
        .child(
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .child(icon(Lucide::ArrowUpDown).size_3p5().flex_shrink_0())
                .child(format!("{transfer} TB transfer"))
                .child(with_tooltip(
                    id,
                    format!(
                        "{transfer} TB of outbound transfer are included each month. Transfer above that is billed at {EXTRA_BANDWIDTH_PRICE} per GB on your next invoice."
                    ),
                    icon(Lucide::Info).size_3p5(),
                )),
        )
}

/// Tarxeta seleccionable dun plan (`OrderServerDialog`, `UpgradeServerDialog`).
fn plan_card(plan: &Plan, selected: bool, id: SharedString) -> Stateful<Div> {
    div()
        .id(id.clone())
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap_1()
        .p_3()
        .rounded(radius::lg())
        .border_1()
        .cursor_pointer()
        .when(selected, |el| el.border_color(color::primary()).bg(color::alpha(color::primary(), 0.05)))
        .when(!selected, |el| el.border_color(color::border()).hover(|s| s.border_color(color::muted_foreground())))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(plan.name.clone()))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color::primary())
                        .child(format_price(plan.price_cents)),
                ),
        )
        .child(plan_specs(plan, SharedString::from(format!("{id}-transfer"))))
}

/// `grid grid-cols-2 gap-2`
fn two_columns<E: IntoElement>(items: Vec<E>) -> Div {
    let mut rows = Vec::new();
    let mut it = items.into_iter().peekable();
    while it.peek().is_some() {
        let row: Vec<E> = it.by_ref().take(2).collect();
        let missing = 2 - row.len();
        rows.push(div().flex().gap_2().children(row).children((0..missing).map(|_| div().flex_1())));
    }
    div().flex().flex_col().gap_2().children(rows)
}

fn summary_row(label: &'static str, value: impl IntoElement) -> Div {
    div()
        .flex()
        .justify_between()
        .child(div().text_color(color::muted_foreground()).child(label))
        .child(div().font_weight(FontWeight::MEDIUM).child(value))
}

fn loading_block(id: &'static str) -> Div {
    div()
        .flex()
        .justify_center()
        .py_6()
        .child(spinner(id))
}

// --- OrderServerDialog ---

struct OrderServerDialog {
    plans: Option<Vec<Plan>>,
    zones: Option<Vec<DataCenter>>,
    selected_plan: String,
    zone: Entity<select_field::State>,
    purchasing: bool,
}

impl OrderServerDialog {
    fn open(window: &mut Window, cx: &mut App) {
        let view = cx.new(|cx| {
            let zone = select_field::state::<&str, &str>("", [], window, cx);
            let this = Self { plans: None, zones: None, selected_plan: String::new(), zone, purchasing: false };
            ui::fetch(cx, |c| async move { cloud_server::get_plans(&c).await }, |this: &mut Self, r, _| {
                this.plans = Some(r.unwrap_or_default());
            });
            let request = api::call(cx, |c| async move { cloud_server::get_data_centers(&c).await });
            cx.spawn_in(window, async move |this, cx| {
                let zones = request.await.unwrap_or_default();
                this.update_in(cx, |this: &mut Self, window, cx| {
                    this.zones = Some(zones);
                    this.refresh_zones(window, cx);
                    cx.notify();
                })
                .ok();
            })
            .detach();
            this
        });
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .w(px(512.))
                .title(dialog_header(
                    "New Cloud Server",
                    Some("We'll provision and configure a server for you automatically. Ready in ~5 minutes."),
                ))
                .child(view.clone())
        });
    }

    /// `availableZones` agrupadas por continente, na orde de `CONTINENT_ORDER`.
    fn refresh_zones(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let zones = self.zones.clone().unwrap_or_default();
        let plan = self.selected_plan.clone();
        let mut options = Vec::new();
        for continent in CONTINENT_ORDER {
            for z in zones
                .iter()
                .filter(|z| z.continent == continent && (plan.is_empty() || z.plans.contains(&plan)))
            {
                let flag = flag_emoji(&z.country_code).map(|f| format!("{f} ")).unwrap_or_default();
                options.push((z.id.clone(), format!("{flag}{} · {continent}", z.description)));
            }
        }
        // `set_items` solta a zona se o plan novo non está nela (`setSelectedZone("")`).
        select_field::set_options(&self.zone, options, window, cx);
    }

    fn purchase(&mut self, cx: &mut Context<Self>) {
        let zone = select_field::value(&self.zone, cx);
        if self.selected_plan.is_empty() || zone.is_empty() || self.purchasing {
            return;
        }
        self.purchasing = true;
        let plan = self.selected_plan.clone();
        ui::fetch(cx, move |c| async move { cloud_server::purchase(&c, &plan, &zone).await }, |this: &mut Self, r, cx| {
            this.purchasing = false;
            match r {
                // `window.location.href = url`: o Checkout de Stripe, no navegador.
                Ok(url) if !url.is_empty() => cx.open_url(&url),
                Ok(_) => {}
                Err(err) => {
                    sonner::error(ui::message(&err), cx);
                }
            }
        });
        cx.notify();
    }
}

impl Render for OrderServerDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (Some(plans), Some(zones)) = (self.plans.clone(), self.zones.clone()) else {
            return div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .py_8()
                .text_color(color::muted_foreground())
                .child(spinner("order-loading"))
                .child(div().text_sm().child("Loading available plans..."))
                .into_any_element();
        };
        let zone_id = select_field::value(&self.zone, cx);
        let plan = plans.iter().find(|p| p.id == self.selected_plan).cloned();
        let zone_info = zones.iter().find(|z| z.id == zone_id).cloned();
        let cards: Vec<Stateful<Div>> = plans
            .iter()
            .map(|p| {
                let id = p.id.clone();
                plan_card(p, self.selected_plan == p.id, format!("order-plan-{}", p.id).into()).on_click(cx.listener(
                    move |this, _, window, cx| {
                        this.selected_plan = id.clone();
                        this.refresh_zones(window, cx);
                        cx.notify();
                    },
                ))
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap_5()
            .pt_2()
            .child(
                form::item()
                    .child(form::label("Plan"))
                    .child(two_columns(cards))
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .text_xs()
                            .text_color(color::muted_foreground())
                            .child("None of these fit your workload?")
                            .child(contact_link("order-contact")),
                    ),
            )
            .child(
                form::item()
                    .child(form::label("Location"))
                    .child(select_field::select(&self.zone, "Select a location...")),
            )
            .when_some(plan.filter(|_| !zone_id.is_empty()), |el, plan| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .p_3()
                        .rounded(radius::lg())
                        .bg(color::muted())
                        .text_sm()
                        .child(summary_row("Plan", plan.name.clone()))
                        .child(summary_row("CPU", format!("{} vCPU", plan.cpus)))
                        .child(summary_row("RAM", format!("{} GB", plan.memory_gb)))
                        .child(summary_row("Storage", format!("{} GB NVMe", plan.storage_gb)))
                        .child(summary_row("Price", format_price(plan.price_cents)))
                        .child(summary_row(
                            "Zone",
                            region_label(
                                zone_info.as_ref().map(|z| z.country_code.as_str()),
                                zone_info.as_ref().map_or(zone_id.as_str(), |z| z.description.as_str()),
                            ),
                        )),
                )
            })
            .child(
                Button::new("order-continue")
                    .full_width()
                    .disabled(self.selected_plan.is_empty() || zone_id.is_empty() || self.purchasing)
                    .loading(self.purchasing)
                    .on_click(cx.listener(|this, _, _, cx| this.purchase(cx)))
                    .child(if self.purchasing { "Redirecting to checkout..." } else { "Continue to payment" }),
            )
            .into_any_element()
    }
}

// --- FirewallDialog ---

struct FirewallDialog {
    cloud_server_id: String,
    data: Option<Result<Firewall, SharedString>>,
    rules: Option<Vec<FirewallRule>>,
    protocol: Entity<select_field::State>,
    ports: Entity<InputState>,
    sources: Entity<InputState>,
    saving: bool,
    disabling: bool,
    _subs: Vec<Subscription>,
}

impl FirewallDialog {
    fn open(cloud_server_id: String, window: &mut Window, cx: &mut App) {
        let view = cx.new(|cx| {
            let protocol = select_field::state("tcp", [("tcp", "TCP"), ("udp", "UDP"), ("icmp", "ICMP")], window, cx);
            let ports = form::input_state("5432 or 8000-9000", window, cx);
            let sources = form::input_state("Anywhere, or 1.2.3.4, 10.0.0.0/8", window, cx);
            let subs = vec![
                cx.subscribe(&protocol, |_, _, _: &select_field::Event, cx| cx.notify()),
                cx.subscribe(&ports, |_, _, _: &InputEvent, cx| cx.notify()),
            ];
            let id = cloud_server_id.clone();
            ui::fetch(cx, move |c| async move { cloud_server::firewall(&c, &id).await }, |this: &mut Self, r, _| match r {
                Ok(fw) => {
                    this.rules = Some(fw.rules.clone());
                    this.data = Some(Ok(fw));
                }
                Err(err) => this.data = Some(Err(ui::message(&err))),
            });
            Self {
                cloud_server_id,
                data: None,
                rules: None,
                protocol,
                ports,
                sources,
                saving: false,
                disabling: false,
                _subs: subs,
            }
        });
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .w(px(672.))
                .title(dialog_header(
                    "Firewall",
                    Some("Incoming traffic is blocked unless a rule allows it. Outgoing traffic is always allowed."),
                ))
                .child(view.clone())
        });
    }

    fn changed(&mut self, result: anyhow::Result<Firewall>, message: &'static str, cx: &mut Context<Self>) {
        match result {
            Ok(fw) => {
                self.rules = Some(fw.rules.clone());
                self.data = Some(Ok(fw));
                sonner::success(message, None, cx);
            }
            Err(err) => {
                sonner::error(ui::message(&err), cx);
            }
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(rules) = self.rules.clone() else { return };
        let was_enabled = matches!(&self.data, Some(Ok(fw)) if fw.enabled);
        self.saving = true;
        let id = self.cloud_server_id.clone();
        ui::fetch(cx, move |c| async move { cloud_server::update_firewall(&c, &id, &rules).await }, move |this: &mut Self, r, cx| {
            this.saving = false;
            this.changed(r, if was_enabled { "Firewall updated" } else { "Firewall enabled" }, cx);
        });
        cx.notify();
    }

    fn disable(&mut self, cx: &mut Context<Self>) {
        self.disabling = true;
        let id = self.cloud_server_id.clone();
        ui::fetch(cx, move |c| async move { cloud_server::disable_firewall(&c, &id).await }, |this: &mut Self, r, cx| {
            this.disabling = false;
            this.changed(r, "Firewall disabled", cx);
        });
        cx.notify();
    }

    fn add_rule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let protocol = select_field::value(&self.protocol, cx);
        let ports = self.ports.read(cx).value().to_string();
        let sources = self.sources.read(cx).value().to_string();
        match build_rule(&protocol, &ports, &sources) {
            Ok(rule) => {
                self.rules.get_or_insert_default().push(rule);
                form::set_input(&self.ports, "", window, cx);
                form::set_input(&self.sources, "", window, cx);
            }
            Err(e) => {
                sonner::error(e, cx);
            }
        }
        cx.notify();
    }

    fn rule_row(rule: &FirewallRule, id: SharedString, remove: Option<OnRemove>) -> Div {
        let lock_tip = if is_anywhere(&rule.sources) {
            "Required by Dokploy to manage this server"
        } else {
            "Private network: only your own servers in this region"
        };
        firewall_grid()
            .px_3()
            .py_2()
            .text_sm()
            .child(div().w(px(80.)).font_weight(FontWeight::MEDIUM).child(rule.protocol.to_uppercase()))
            .child(div().w(px(120.)).child(if rule.protocol == "icmp" {
                "—".to_string()
            } else {
                rule.ports.clone().unwrap_or_default()
            }))
            .child(div().flex_1().min_w_0().truncate().text_color(color::muted_foreground()).child(format_sources(&rule.sources)))
            .child(div().w(px(40.)).flex().justify_center().child(match remove {
                None => with_tooltip(id, lock_tip, icon(Lucide::Lock).text_color(color::muted_foreground())).into_any_element(),
                Some(on_click) => Button::new(id)
                    .variant(Variant::Ghost)
                    .size(Size::IconSm)
                    .size_8()
                    .on_click(on_click)
                    .child(trash_2().text_color(color::destructive()))
                    .into_any_element(),
            }))
    }
}

/// `grid grid-cols-[80px_120px_1fr_40px] gap-2`
fn firewall_grid() -> Div {
    div().flex().items_center().gap_2()
}

impl Render for FirewallDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = color::muted_foreground();
        let content = match (&self.data, &self.rules) {
            (Some(Err(e)), _) => div().text_sm().text_color(color::destructive()).child(e.clone()),
            (Some(Ok(data)), Some(rules)) => {
                let weak = cx.entity().downgrade();
                let is_icmp = select_field::value(&self.protocol, cx) == "icmp";
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .when(!data.enabled, |el| {
                        el.child(
                            div()
                                .flex()
                                .gap_2()
                                .p_3()
                                .rounded(radius::lg())
                                .bg(color::muted())
                                .text_sm()
                                .child(icon(Lucide::CircleAlert).flex_shrink_0().mt_0p5())
                                .child("No firewall: every port on this server is open. Enable it to only allow the ports below."),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .rounded(radius::lg())
                            .border_1()
                            .border_color(color::border())
                            .child(
                                firewall_grid()
                                    .px_3()
                                    .py_2()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(muted)
                                    .child(div().w(px(80.)).child("Protocol"))
                                    .child(div().w(px(120.)).child("Ports"))
                                    .child(div().flex_1().child("Sources"))
                                    .child(div().w(px(40.))),
                            )
                            .children(data.system_rules.iter().enumerate().map(|(i, rule)| {
                                Self::rule_row(rule, format!("fw-system-{i}").into(), None).border_t_1().border_color(color::border())
                            }))
                            .children(rules.iter().enumerate().map(|(i, rule)| {
                                let weak = weak.clone();
                                Self::rule_row(
                                    rule,
                                    format!("fw-rule-{i}").into(),
                                    Some(Box::new(move |_, _, cx| {
                                        weak.update(cx, |this, cx| {
                                            if let Some(rules) = &mut this.rules
                                                && i < rules.len()
                                            {
                                                rules.remove(i);
                                            }
                                            cx.notify();
                                        })
                                        .ok();
                                    })),
                                )
                                .border_t_1()
                                .border_color(color::border())
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(form::label("Add a rule"))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().w(px(110.)).child(select_field::select(&self.protocol, "")))
                                    .child(div().flex_1().child(if is_icmp {
                                        crate::components::dashboard::shared::form::disabled_input("", false).into_any_element()
                                    } else {
                                        form::text_input(&self.ports).into_any_element()
                                    }))
                                    .child(div().flex_1().child(form::text_input(&self.sources)))
                                    .child(
                                        Button::new("fw-add-rule")
                                            .variant(Variant::Outline)
                                            .on_click(cx.listener(|this, _, window, cx| this.add_rule(window, cx)))
                                            .child(icon(Lucide::Plus)),
                                    ),
                            )
                            .child(div().flex().flex_wrap().gap_1p5().children(FIREWALL_PRESETS.iter().map(|(label, port)| {
                                let port = *port;
                                div()
                                    .id(SharedString::from(format!("fw-preset-{label}")))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        select_field::set_value(&this.protocol, "tcp", window, cx);
                                        form::set_input(&this.ports, port, window, cx);
                                        cx.notify();
                                    }))
                                    .child(badge(BadgeVariant::Outline, format!("{label} {port}")))
                            })))
                            .child(div().text_xs().text_color(muted).child(
                                "Leave sources empty to allow any IP. Only open database ports to the IPs that need them.",
                            )),
                    )
            }
            _ => loading_block("fw-loading"),
        };
        let (enabled, can_save) = match (&self.data, &self.rules) {
            (Some(Ok(data)), Some(rules)) => (data.enabled, !data.enabled || rules != &data.rules),
            _ => (false, false),
        };
        let weak = cx.entity().downgrade();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(content)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().when(enabled, |el| {
                        el.child(
                            Button::new("fw-disable")
                                .variant(Variant::Ghost)
                                .disabled(self.disabling)
                                .text_color(color::destructive())
                                .on_click(move |_, window, cx| {
                                    let weak = weak.clone();
                                    dialog_action::confirm_destructive(
                                        window,
                                        cx,
                                        "Disable Firewall",
                                        "The firewall will be removed and every port on this server will be open to the internet.",
                                        move |_, cx| {
                                            weak.update(cx, |this, cx| this.disable(cx)).ok();
                                        },
                                    )
                                })
                                .child("Disable firewall"),
                        )
                    }))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                Button::new("fw-close")
                                    .variant(Variant::Secondary)
                                    .on_click(|_, window, cx| window.close_dialog(cx))
                                    .child("Close"),
                            )
                            .child(
                                Button::new("fw-save")
                                    .disabled(!can_save || self.saving)
                                    .loading(self.saving)
                                    .on_click(cx.listener(|this, _, _, cx| this.save(cx)))
                                    .child(if enabled { "Save changes" } else { "Enable firewall" }),
                            ),
                    ),
            )
    }
}

// --- UpgradeServerDialog ---

struct UpgradeServerDialog {
    cloud_server_id: String,
    options: Option<Vec<Plan>>,
    selected_plan: String,
    preview: Option<UpgradePreview>,
    loading_preview: bool,
    upgrading: bool,
    on_upgraded: OnChange,
}

impl UpgradeServerDialog {
    fn open(cloud_server_id: String, on_upgraded: OnChange, window: &mut Window, cx: &mut App) {
        let view = cx.new(|cx| {
            let id = cloud_server_id.clone();
            ui::fetch(cx, move |c| async move { cloud_server::upgrade_options(&c, &id).await }, |this: &mut Self, r, _| {
                this.options = Some(r.unwrap_or_default());
            });
            Self {
                cloud_server_id,
                options: None,
                selected_plan: String::new(),
                preview: None,
                loading_preview: false,
                upgrading: false,
                on_upgraded,
            }
        });
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .w(px(512.))
                .title(dialog_header(
                    "Upgrade Server",
                    Some("Move this server to a bigger plan. Your IP address, apps and data stay the same."),
                ))
                .child(view.clone())
        });
    }

    fn select(&mut self, plan: String, cx: &mut Context<Self>) {
        self.selected_plan = plan.clone();
        self.preview = None;
        self.loading_preview = true;
        let id = self.cloud_server_id.clone();
        let requested = plan.clone();
        ui::fetch(cx, move |c| async move { cloud_server::upgrade_preview(&c, &id, &plan).await }, move |this: &mut Self, r, _| {
            // Só vale a resposta do último plan escollido.
            if this.selected_plan == requested {
                this.loading_preview = false;
                this.preview = r.ok();
            }
        });
        cx.notify();
    }

    fn upgrade(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(preview) = self.preview.clone() else { return };
        self.upgrading = true;
        let (id, plan) = (self.cloud_server_id.clone(), self.selected_plan.clone());
        let request = api::call(cx, move |c| async move { cloud_server::upgrade(&c, &id, &plan, preview.proration_date).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.upgrading = false;
                match result {
                    Ok(()) => {
                        sonner::success("Upgrade started. Your server will be back online in a few minutes.", None, cx);
                        (this.on_upgraded)(cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        sonner::error(ui::message(&err), cx);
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

impl Render for UpgradeServerDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = color::muted_foreground();
        let body = match &self.options {
            None => loading_block("upgrade-loading"),
            Some(options) if options.is_empty() => div()
                .flex()
                .flex_wrap()
                .gap_1()
                .py_4()
                .text_sm()
                .text_color(muted)
                .child("This server is already on the largest plan available in its location. Need something bigger?")
                .child(contact_link("upgrade-contact-empty")),
            Some(options) => {
                let cards: Vec<Stateful<Div>> = options
                    .iter()
                    .map(|p| {
                        let id = p.id.clone();
                        plan_card(p, self.selected_plan == p.id, format!("upgrade-plan-{}", p.id).into())
                            .on_click(cx.listener(move |this, _, _, cx| this.select(id.clone(), cx)))
                    })
                    .collect();
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(two_columns(cards))
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .text_xs()
                            .text_color(muted)
                            .child("None of these fit your workload?")
                            .child(contact_link("upgrade-contact")),
                    )
                    .when(!self.selected_plan.is_empty(), |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .p_3()
                                .rounded(radius::lg())
                                .bg(color::muted())
                                .text_sm()
                                .child(match (&self.preview, self.loading_preview) {
                                    (Some(p), false) => div()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(summary_row("Due today (prorated)", format_money(p.amount_due, &p.currency)))
                                        .child(summary_row("Then, per month", format_money(p.new_monthly_amount, &p.currency))),
                                    _ => div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .text_color(muted)
                                        .child(spinner("upgrade-preview-loading"))
                                        .child("Calculating price..."),
                                }),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .text_xs()
                            .text_color(muted)
                            .child(icon(Lucide::CircleAlert).flex_shrink_0())
                            .child(
                                "The server will be offline for a few minutes while it is resized. The disk grows with the new plan, so this can't be undone.",
                            ),
                    )
            }
        };
        let ready = self.preview.is_some() && !self.loading_preview;
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(body)
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("upgrade-cancel")
                            .variant(Variant::Secondary)
                            .on_click(|_, window, cx| window.close_dialog(cx))
                            .child("Cancel"),
                    )
                    .child(
                        Button::new("upgrade-submit")
                            .disabled(!ready || self.upgrading)
                            .loading(self.upgrading)
                            .on_click(cx.listener(|this, _, window, cx| this.upgrade(window, cx)))
                            .child(match (&self.preview, ready) {
                                (Some(p), true) => format!("Upgrade and pay {}", format_money(p.amount_due, &p.currency)),
                                _ => "Upgrade".into(),
                            }),
                    ),
            )
    }
}

// --- TerminateServerDialog ---

struct TerminateServerDialog {
    server_name: String,
    services: Option<Entity<ServerServices>>,
    confirmation: Entity<InputState>,
    on_confirm: OnChange,
    _subs: Vec<Subscription>,
}

impl TerminateServerDialog {
    fn open(server_id: Option<String>, server_name: String, on_confirm: OnChange, window: &mut Window, cx: &mut App) {
        let view = cx.new(|cx| {
            let confirmation = form::input_state("Enter the server name to confirm", window, cx);
            let services = server_id.filter(|s| !s.is_empty()).map(|id| cx.new(|cx| ServerServices::new(id, cx)));
            let mut subs = vec![cx.subscribe(&confirmation, |_, _, _: &InputEvent, cx| cx.notify())];
            if let Some(s) = &services {
                subs.push(cx.observe(s, |_, _, cx| cx.notify()));
                subs.push(cx.subscribe(s, |_, _, _: &ServicesEvent, cx| cx.notify()));
            }
            Self { server_name, services, confirmation, on_confirm, _subs: subs }
        });
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .w(px(512.))
                .title(dialog_header(
                    "Terminate Server",
                    Some(
                        "This will permanently destroy the server and all data on it. This action cannot be undone. The unused time of the period you already paid is added to your balance as credit and discounted from your next invoice.",
                    ),
                ))
                .child(view.clone())
        });
    }
}

impl Render for TerminateServerDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // `useServerServices(serverId ?? "", open && !!serverId)`
        let services = self.services.as_ref().map(|s| (s.clone(), s.read(cx).services.clone()));
        let loading = services.as_ref().is_some_and(|(_, list)| list.is_none());
        let count = services.as_ref().and_then(|(_, l)| l.as_ref().map(Vec::len)).unwrap_or(0);
        let has_services = count > 0;
        let name = self.server_name.clone();
        let body = if loading {
            loading_block("terminate-loading")
        } else if has_services {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(alert_block(
                    AlertType::Warning,
                    format!(
                        "This server has {count} service{}. Delete them or move them to another server before terminating it.",
                        if count == 1 { "" } else { "s" }
                    ),
                ))
                .children(services.map(|(s, _)| s))
        } else {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_1()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .child("To confirm, type")
                        .child(
                            div()
                                .id("terminate-copy-name")
                                .cursor_pointer()
                                .on_click(move |_, _, cx| ui::copy(name.clone(), "Copied to clipboard. Be careful!", cx))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .p_2()
                                        .rounded(radius::md())
                                        .border_1()
                                        .border_color(color::border())
                                        .hover(|s| s.border_color(color::primary()))
                                        .child(self.server_name.clone())
                                        .child(icon(Lucide::Copy).size_3p5().text_color(color::muted_foreground())),
                                ),
                        )
                        .child("in the box below:"),
                )
                .child(form::text_input(&self.confirmation))
        };
        let matches = self.confirmation.read(cx).value() == self.server_name;
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(body)
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("terminate-cancel")
                            .variant(Variant::Secondary)
                            .on_click(|_, window, cx| window.close_dialog(cx))
                            .child("Cancel"),
                    )
                    .child(
                        Button::new("terminate-confirm")
                            .variant(Variant::Destructive)
                            .disabled(has_services || !matches)
                            .on_click(cx.listener(|this, _, window, cx| {
                                (this.on_confirm)(cx);
                                window.close_dialog(cx);
                            }))
                            .child("Terminate"),
                    ),
            )
    }
}

// --- ShowCloudServers ---

/// `POWER_ACTION_LABELS`
fn power_label(action: &str) -> &'static str {
    match action {
        "reboot" => "Restarting",
        "shutdown" => "Stopping",
        _ => "Starting",
    }
}

/// Estado de cada `CloudServerRow`.
#[derive(Default)]
struct RowState {
    open: bool,
    vm: Option<VmInfo>,
    /// `pending`: a acción de DigitalOcean en curso.
    pending: Option<(i64, &'static str)>,
    /// `powerAction.isPending`
    sending: bool,
    _poll: Option<Task<()>>,
}

pub struct ShowCloudServers {
    servers: Option<Vec<CloudServer>>,
    plans: Option<Vec<Plan>>,
    credit_cents: i64,
    rows: HashMap<String, RowState>,
    reconnecting: bool,
    opening_portal: bool,
    _poll: Option<Task<()>>,
}

impl ShowCloudServers {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            servers: None,
            plans: None,
            credit_cents: 0,
            rows: HashMap::new(),
            reconnecting: false,
            opening_portal: false,
            _poll: None,
        };
        this.refetch(cx);
        this.refetch_credit(cx);
        this
    }

    /// `cloudServer.list` cun `refetchInterval` de 5 s mentres algún está en curso.
    fn refetch(&mut self, cx: &mut Context<Self>) {
        self._poll = Some(cx.spawn(async move |this, cx| {
            loop {
                let request = cx.update(|cx| api::call(cx, |c| async move { cloud_server::list(&c).await }));
                let result = request.await;
                let Ok(in_progress) = this.update(cx, |this, cx| {
                    let servers = result.unwrap_or_default();
                    let in_progress = servers.iter().any(|s| IN_PROGRESS_STATUSES.contains(&s.status.as_str()));
                    this.apply_servers(servers, cx);
                    in_progress
                }) else {
                    break;
                };
                if !in_progress {
                    break;
                }
                cx.background_executor().timer(Duration::from_secs(5)).await;
            }
        }));
    }

    fn apply_servers(&mut self, servers: Vec<CloudServer>, cx: &mut Context<Self>) {
        self.rows.retain(|id, _| servers.iter().any(|s| &s.cloud_server_id == id));
        for s in &servers {
            let has_vm = s.status == "ready" && s.provider_vm_id.is_some();
            let row = self.rows.entry(s.cloud_server_id.clone()).or_default();
            if has_vm && row.vm.is_none() {
                self.fetch_vm(s.cloud_server_id.clone(), cx);
            }
        }
        // `getPlans` con `enabled: !!servers?.length`
        if !servers.is_empty() && self.plans.is_none() {
            ui::fetch(cx, |c| async move { cloud_server::get_plans(&c).await }, |this: &mut Self, r, _| {
                this.plans = r.ok();
            });
        }
        self.servers = Some(servers);
        cx.notify();
    }

    fn refetch_credit(&mut self, cx: &mut Context<Self>) {
        ui::fetch(cx, |c| async move { cloud_server::credit_balance(&c).await }, |this: &mut Self, r, _| {
            this.credit_cents = r.unwrap_or(0);
        });
    }

    fn fetch_vm(&mut self, id: String, cx: &mut Context<Self>) {
        let key = id.clone();
        ui::fetch(cx, move |c| async move { cloud_server::vm_info(&c, &id).await }, move |this: &mut Self, r, _| {
            if let (Some(row), Ok(vm)) = (this.rows.get_mut(&key), r) {
                row.vm = Some(vm);
            }
        });
    }

    fn reconnect(&mut self, id: String, cx: &mut Context<Self>) {
        self.reconnecting = true;
        ui::fetch(cx, move |c| async move { cloud_server::reconnect(&c, &id).await }, |this: &mut Self, r, cx| {
            this.reconnecting = false;
            match r {
                Ok(()) => {
                    sonner::success("Server reconnected successfully.", None, cx);
                    this.refetch(cx);
                }
                Err(err) => {
                    sonner::error(ui::message(&err), cx);
                }
            }
        });
        cx.notify();
    }

    fn delete(&mut self, id: String, cx: &mut Context<Self>) {
        ui::fetch(cx, move |c| async move { cloud_server::delete(&c, &id).await }, |this: &mut Self, r, cx| match r {
            Ok(()) => {
                sonner::success("Server is being terminated.", None, cx);
                this.refetch(cx);
                this.refetch_credit(cx);
            }
            Err(err) => {
                sonner::error(ui::message(&err), cx);
            }
        });
    }

    fn open_portal(&mut self, cx: &mut Context<Self>) {
        self.opening_portal = true;
        ui::fetch(cx, |c| async move { stripe::create_customer_portal_session(&c).await }, |this: &mut Self, r, cx| {
            this.opening_portal = false;
            match r {
                Ok(url) if !url.is_empty() => cx.open_url(&url),
                Ok(_) => {}
                Err(err) => {
                    sonner::error(ui::message(&err), cx);
                }
            }
        });
        cx.notify();
    }

    /// `powerAction` e despois `powerActionStatus` cada 3 s ata que remata.
    fn power(&mut self, id: String, action: &'static str, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get_mut(&id) else { return };
        row.sending = true;
        let key = id.clone();
        row._poll = Some(cx.spawn(async move |this, cx| {
            let (id2, key2) = (id.clone(), key.clone());
            let request = cx.update(|cx| api::call(cx, move |c| async move { cloud_server::power_action(&c, &id2, action).await }));
            let started = request.await;
            let action_id = match started {
                Ok(a) => {
                    let ok = this.update(cx, |this, cx| {
                        if let Some(row) = this.rows.get_mut(&key2) {
                            row.sending = false;
                            row.pending = Some((a.id, action));
                        }
                        cx.notify();
                    });
                    if ok.is_err() {
                        return;
                    }
                    a.id
                }
                Err(err) => {
                    this.update(cx, |this, cx| {
                        if let Some(row) = this.rows.get_mut(&key2) {
                            row.sending = false;
                        }
                        sonner::error(ui::message(&err), cx);
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            };
            loop {
                cx.background_executor().timer(Duration::from_secs(3)).await;
                let id3 = id.clone();
                let request = cx.update(|cx| {
                    api::call(cx, move |c| async move { cloud_server::power_action_status(&c, &id3, action_id).await })
                });
                let Ok(status) = request.await else { continue };
                if status.status == "in-progress" {
                    continue;
                }
                this.update(cx, |this, cx| {
                    if status.status == "errored" {
                        sonner::error(format!("{} the server failed", power_label(action)), cx);
                    }
                    if let Some(row) = this.rows.get_mut(&key) {
                        row.pending = None;
                    }
                    // `utils.cloudServer.vmInfo.invalidate`
                    this.fetch_vm(key.clone(), cx);
                    cx.notify();
                })
                .ok();
                break;
            }
        }));
        cx.notify();
    }

    /// `PowerControls`
    fn power_controls(&self, s: &CloudServer, cx: &mut Context<Self>) -> Option<Div> {
        let row = self.rows.get(&s.cloud_server_id)?;
        let id = s.cloud_server_id.clone();
        if row.pending.is_some() || row.sending {
            let label = row.pending.map_or("Sending", |(_, a)| power_label(a));
            return Some(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .h_5()
                    .px_2()
                    .rounded(radius::md())
                    .bg(color::secondary())
                    .text_xs()
                    .child(spinner(SharedString::from(format!("power-{id}"))))
                    .child(format!("{label}...")),
            );
        }
        let state = row.vm.as_ref().map(|v| v.status.as_str());
        if state == Some("off") {
            let weak = cx.entity().downgrade();
            return Some(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(badge(BadgeVariant::Outline, "Stopped"))
                    .child(with_tooltip(
                        SharedString::from(format!("tip-start-{id}")),
                        "Start server",
                        Button::new(SharedString::from(format!("start-{id}")))
                            .variant(Variant::Ghost)
                            .size(Size::Sm)
                            .on_click(move |_, _, cx| {
                                weak.update(cx, |this, cx| this.power(id.clone(), "power_on", cx)).ok();
                            })
                            .child(icon(Lucide::Play)),
                    )),
            );
        }
        if state != Some("active") {
            return None;
        }
        let confirm_button = |key: &'static str, glyph: Lucide, tip: &'static str, title: &'static str, desc: &'static str, action: &'static str, destructive: bool| {
            let weak = cx.entity().downgrade();
            let id = id.clone();
            with_tooltip(
                SharedString::from(format!("tip-{key}-{id}")),
                tip,
                Button::new(SharedString::from(format!("{key}-{id}")))
                    .variant(Variant::Ghost)
                    .size(Size::Sm)
                    .on_click(move |_, window, cx| {
                        let (weak, id) = (weak.clone(), id.clone());
                        let run = move |_: &mut Window, cx: &mut App| {
                            weak.update(cx, |this, cx| this.power(id.clone(), action, cx)).ok();
                        };
                        if destructive {
                            dialog_action::confirm_destructive(window, cx, title, desc, run);
                        } else {
                            dialog_action::confirm(window, cx, title, desc, run);
                        }
                    })
                    .child(icon(glyph)),
            )
        };
        Some(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(confirm_button(
                    "reboot",
                    Lucide::RotateCw,
                    "Restart server",
                    "Restart Server",
                    "The server will reboot. Your applications will be unavailable for a minute or two.",
                    "reboot",
                    // `DialogAction` sen `type`: "destructive" por defecto.
                    true,
                ))
                .child(confirm_button(
                    "shutdown",
                    Lucide::Power,
                    "Stop server",
                    "Stop Server",
                    "The server will shut down and your applications will be offline until you start it again. Stopped servers are still billed.",
                    "shutdown",
                    true,
                )),
        )
    }

    /// `DetailItem`
    fn detail(label: &'static str, value: impl IntoElement, copy: Option<String>, id: &str) -> Div {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .min_w_0()
            .child(div().flex_shrink_0().text_color(color::muted_foreground()).child(label))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .min_w_0()
                    .font_weight(FontWeight::MEDIUM)
                    .child(div().truncate().child(value))
                    .when_some(copy, |el, value| {
                        el.child(with_tooltip(
                            SharedString::from(format!("tip-copy-{label}-{id}")),
                            format!("Copy {label}"),
                            Button::new(SharedString::from(format!("copy-{label}-{id}")))
                                .variant(Variant::Ghost)
                                .size(Size::IconXs)
                                .size_6()
                                .on_click(move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(value.clone()));
                                    sonner::success(format!("{label} copied"), None, cx);
                                })
                                .child(icon(Lucide::Copy).size_3()),
                        ))
                    }),
            )
    }

    /// `CloudServerRow`
    fn server_row(&self, s: &CloudServer, width: f32, cx: &mut Context<Self>) -> Div {
        let id = s.cloud_server_id.clone();
        let row = self.rows.get(&id);
        let open = row.is_some_and(|r| r.open);
        let vm = row.and_then(|r| r.vm.clone());
        let plan = self.plans.as_ref().and_then(|p| p.iter().find(|p| p.id == s.plan)).cloned();
        let (label, variant, glyph, spinning) = status_info(&s.status);
        let has_vm = s.status == "ready" && s.provider_vm_id.is_some();
        let region_name = vm.as_ref().map_or(s.region_name.clone(), |v| v.region_name.clone());
        let country = s.country_code.clone();
        let muted = color::muted_foreground();
        let ready_or_suspended = s.status == "ready" || s.status == "suspended";
        let weak = cx.entity().downgrade();

        let status_badge = badge(variant, label).flex().items_center().gap_1().child(if spinning {
            spinner(SharedString::from(format!("status-{id}"))).into_any_element()
        } else {
            icon(glyph).size_3().into_any_element()
        });

        let trigger = div()
            .id(SharedString::from(format!("row-toggle-{id}")))
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap_3()
            .cursor_pointer()
            .on_click(cx.listener({
                let id = id.clone();
                move |this, _, _, cx| {
                    let row = this.rows.entry(id.clone()).or_default();
                    row.open = !row.open;
                    cx.notify();
                }
            }))
            .child(icon(if open { Lucide::ChevronDown } else { Lucide::ChevronRight }).flex_shrink_0().text_color(muted))
            .child(icon(Lucide::Server).size_5().flex_shrink_0().text_color(muted))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(plan.as_ref().map_or(s.plan.clone(), |p| p.name.clone())))
                            .child(status_badge),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(muted)
                            .child(div().truncate().child(
                                [s.hostname.clone(), s.ip_address.clone()].into_iter().flatten().filter(|v| !v.is_empty()).collect::<Vec<_>>().join(" · "),
                            ))
                            .child("·")
                            .child(region_label(country.as_deref(), &region_name)),
                    )
                    .when_some(
                        s.error_message.clone().filter(|_| s.status == "error" || s.status == "ready"),
                        |el, e| el.child(div().text_xs().text_color(color::destructive()).child(e)),
                    )
                    .when_some(
                        s.suspended_at.as_deref().and_then(parse_date).filter(|_| s.status == "suspended"),
                        |el, at| {
                            let deadline = at.checked_add_days(Days::new(UNPAID_GRACE_DAYS)).unwrap_or(at);
                            el.child(div().text_xs().text_color(color::destructive()).child(format!(
                                "Payment failed. The server and all its data will be deleted on {} unless the payment is completed.",
                                format_day(deadline)
                            )))
                        },
                    ),
            );

        let mut actions = div().flex().flex_shrink_0().items_center().gap_2();
        if has_vm {
            actions = actions.children(self.power_controls(s, cx)).child(with_tooltip(
                SharedString::from(format!("tip-fw-{id}")),
                "Firewall",
                Button::new(SharedString::from(format!("fw-{id}")))
                    .variant(Variant::Ghost)
                    .size(Size::Sm)
                    .on_click({
                        let id = id.clone();
                        move |_, window, cx| FirewallDialog::open(id.clone(), window, cx)
                    })
                    .child(icon(Lucide::Shield)),
            ));
        }
        if s.status == "ready" && s.stripe_subscription_id.is_some() {
            let weak = weak.clone();
            let id = id.clone();
            actions = actions.child(with_tooltip(
                SharedString::from(format!("tip-upgrade-{id}")),
                "Upgrade server",
                Button::new(SharedString::from(format!("upgrade-{id}")))
                    .variant(Variant::Ghost)
                    .size(Size::Sm)
                    .on_click(move |_, window, cx| {
                        let weak = weak.clone();
                        UpgradeServerDialog::open(
                            id.clone(),
                            Rc::new(move |cx| {
                                weak.update(cx, |this, cx| this.refetch(cx)).ok();
                            }),
                            window,
                            cx,
                        )
                    })
                    .child(icon(Lucide::CircleArrowUp)),
            ));
        }
        if s.status == "suspended" {
            actions = actions.child(
                Button::new(SharedString::from(format!("update-payment-{id}")))
                    .variant(Variant::Outline)
                    .size(Size::Sm)
                    .disabled(self.opening_portal)
                    .on_click(cx.listener(|this, _, _, cx| this.open_portal(cx)))
                    .child(icon(Lucide::CreditCard).size_3p5())
                    .child("Update payment"),
            );
        }
        if ready_or_suspended && s.server_id.is_none() {
            let id2 = id.clone();
            actions = actions.child(with_tooltip(
                SharedString::from(format!("tip-reconnect-{id}")),
                "Link this server to Dokploy again",
                Button::new(SharedString::from(format!("reconnect-{id}")))
                    .variant(Variant::Outline)
                    .size(Size::Sm)
                    .disabled(self.reconnecting)
                    .on_click(cx.listener(move |this, _, _, cx| this.reconnect(id2.clone(), cx)))
                    .child(if self.reconnecting {
                        spinner(SharedString::from(format!("reconnecting-{id}"))).into_any_element()
                    } else {
                        icon(Lucide::RefreshCw).size_3p5().into_any_element()
                    })
                    .child("Reconnect"),
            ));
        }
        if ready_or_suspended && s.server.is_some() {
            let server_id = s.server_id.clone();
            actions = actions.child(with_tooltip(
                SharedString::from(format!("tip-terminal-{id}")),
                "Open the server terminal",
                // `/dashboard/settings/servers?terminal=<id>` abre alí o terminal: aquí ábrese directamente.
                Button::new(SharedString::from(format!("terminal-{id}")))
                    .variant(Variant::Outline)
                    .size(Size::Sm)
                    .on_click(move |_, window, cx| terminal_modal::open(server_id.clone(), window, cx))
                    .child(icon(Lucide::SquareTerminal).size_3p5())
                    .child("Terminal"),
            ));
        }
        if !IN_PROGRESS_STATUSES.contains(&s.status.as_str()) {
            let (server_id, name, weak, id2) = (
                s.server_id.clone(),
                s.hostname.clone().unwrap_or_else(|| s.cloud_server_id.clone()),
                weak.clone(),
                id.clone(),
            );
            actions = actions.child(with_tooltip(
                SharedString::from(format!("tip-terminate-{id}")),
                "Terminate server",
                Button::new(SharedString::from(format!("terminate-{id}")))
                    .variant(Variant::Ghost)
                    .size(Size::Sm)
                    .on_click(move |_, window, cx| {
                        let (weak, id) = (weak.clone(), id2.clone());
                        TerminateServerDialog::open(
                            server_id.clone(),
                            name.clone(),
                            Rc::new(move |cx| {
                                weak.update(cx, |this, cx| this.delete(id.clone(), cx)).ok();
                            }),
                            window,
                            cx,
                        )
                    })
                    .child(trash_2().text_color(color::destructive())),
            ));
        }

        let details = open.then(|| {
            let mut items: Vec<Div> = Vec::new();
            if let Some(plan) = &plan {
                items.push(Self::detail("CPU", format!("{} vCPU", plan.cpus), None, &id));
                items.push(Self::detail("RAM", format!("{} GB", plan.memory_gb), None, &id));
                items.push(Self::detail("Storage", format!("{} GB NVMe", plan.storage_gb), None, &id));
                items.push(Self::detail("Price", format_price(plan.price_cents), None, &id));
                items.push(Self::detail("Transfer included", format!("{} TB / month", plan.transfer_tb), None, &id));
            }
            items.push(Self::detail(
                "Bandwidth used",
                format!("{:.2} GB", s.bandwidth_bytes / 1024f64.powi(3)),
                None,
                &id,
            ));
            items.push(Self::detail("Location", region_label(country.as_deref(), &region_name), None, &id));
            if let Some(vm) = &vm {
                items.push(Self::detail("OS", vm.os.clone(), None, &id));
            }
            if let Some(ip) = s.ip_address.clone().filter(|ip| !ip.is_empty()) {
                items.push(Self::detail("Public IP", ip.clone(), Some(ip.clone()), &id));
                let ssh = format!("ssh root@{ip}");
                items.push(Self::detail(
                    "SSH",
                    div().font_family("monospace").text_xs().child(ssh.clone()),
                    Some(ssh),
                    &id,
                ));
            }
            if let Some(ip) = vm.as_ref().and_then(|v| v.private_ip.clone()) {
                items.push(Self::detail("Private IP", ip.clone(), Some(ip), &id));
            }
            if let Some(created) = parse_date(&s.created_at) {
                items.push(Self::detail(
                    "Created",
                    format!("{} ({})", format_day(created), format_distance_to_now(created)),
                    None,
                    &id,
                ));
            }
            if let Some(server) = &s.server {
                items.push(Self::detail(
                    "Dokploy server",
                    div()
                        .id(SharedString::from(format!("dokploy-server-{id}")))
                        .cursor_pointer()
                        .hover(|s| s.underline())
                        .on_click(|_, window, cx| router::navigate(Route::Settings(Settings::Servers), window, cx))
                        .child(server.name.clone()),
                    None,
                    &id,
                ));
            }
            // `grid grid-cols-1 md:grid-cols-2 gap-x-10 gap-y-2`
            let cols = if width >= 768. { 2 } else { 1 };
            let mut rows = Vec::new();
            let mut it = items.into_iter().peekable();
            while it.peek().is_some() {
                let row: Vec<Div> = it.by_ref().take(cols).map(|d| d.flex_1()).collect();
                let missing = cols - row.len();
                rows.push(div().flex().gap_10().children(row).children((0..missing).map(|_| div().flex_1())));
            }
            div()
                .flex()
                .flex_col()
                .gap_2()
                .px_4()
                .py_3()
                .border_t_1()
                .border_color(color::border())
                .text_sm()
                .children(rows)
        });

        div()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .child(div().flex().items_center().justify_between().gap_3().p_4().child(trigger).child(actions))
            .children(details)
    }
}

impl Render for ShowCloudServers {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = f32::from(window.viewport_size().width);
        let muted = color::muted_foreground();
        let list = match self.servers.clone() {
            None => div().flex().justify_center().py_8().child(spinner("cloud-servers-loading")),
            Some(servers) if servers.is_empty() => div()
                .flex()
                .flex_col()
                .items_center()
                .py_12()
                .rounded(radius::lg())
                .border_1()
                .border_dashed()
                .border_color(color::border())
                .text_center()
                .child(icon(Lucide::Server).size_10().mb_3().text_color(muted))
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).child("No cloud servers yet"))
                .child(
                    div()
                        .mt_1()
                        .text_xs()
                        .text_color(muted)
                        .child("Order a server and we'll provision and configure it for you automatically."),
                ),
            Some(servers) => {
                let rows: Vec<Div> = servers.iter().map(|s| self.server_row(s, width, cx)).collect();
                div().flex().flex_col().gap_3().children(rows)
            }
        };
        shell::settings_card(
            shell::max_w_5xl(),
            div()
                .flex()
                .flex_col()
                .child(shell::header(Lucide::Server, "Billing", "Manage your subscription and servers"))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .px_6()
                        .py_4()
                        .border_t_1()
                        .border_color(color::border())
                        .child(nav(&Settings::CloudServers))
                        .child(
                            div()
                                .mt_6()
                                .flex()
                                .flex_col()
                                .gap_4()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .child(div().text_base().font_weight(FontWeight::SEMIBOLD).child("Cloud Servers"))
                                                .child(div().text_sm().text_color(muted).child(
                                                    "Servers provided by Dokploy Cloud, billed separately from your plan",
                                                ))
                                                .when(self.credit_cents != 0, |el| {
                                                    el.child(div().text_sm().text_color(muted).child(format!(
                                                        "Credit balance: ${:.2}, applied to your next invoice",
                                                        self.credit_cents as f64 / 100.
                                                    )))
                                                }),
                                        )
                                        .child(
                                            Button::new("new-cloud-server")
                                                .size(Size::Sm)
                                                .on_click(|_, window, cx| OrderServerDialog::open(window, cx))
                                                .child(icon(Lucide::Plus))
                                                .child("New Cloud Server"),
                                        ),
                                )
                                .child(list),
                        ),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{build_rule, flag_emoji, format_price, format_sources, is_anywhere, status_info};

    #[test]
    fn helpers_like_dokploy() {
        assert_eq!(format_price(1999), "$19.99/mo");
        assert_eq!(flag_emoji("de").as_deref(), Some("🇩🇪"));
        assert_eq!(flag_emoji("x"), None);
        let any = vec!["0.0.0.0/0".to_string(), "::/0".to_string()];
        assert!(is_anywhere(&any));
        assert_eq!(format_sources(&any), "Anywhere");
        assert_eq!(format_sources(&["1.2.3.4".to_string()]), "1.2.3.4");
        assert_eq!(status_info("weird").0, "Error");
    }

    #[test]
    fn firewall_rules() {
        assert!(build_rule("tcp", " ", "").is_err());
        let r = build_rule("tcp", "5432", "1.2.3.4, 10.0.0.0/8").unwrap();
        assert_eq!(r.ports.as_deref(), Some("5432"));
        assert_eq!(r.sources, vec!["1.2.3.4", "10.0.0.0/8"]);
        let icmp = build_rule("icmp", "", "").unwrap();
        assert!(icmp.ports.is_none() && is_anywhere(&icmp.sources));
    }
}
