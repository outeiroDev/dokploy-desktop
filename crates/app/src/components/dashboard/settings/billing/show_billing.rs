//! ≈ `components/dashboard/settings/billing/show-billing.tsx` (`ShowBilling`): plan actual,
//! servidores usados, cambio de plan (`stripe.upgradeSubscription`) e as tarxetas de prezos.
//!
//! O checkout dun plan novo usa Stripe.js no navegador (`stripe.redirectToCheckout` co
//! `sessionId` de `stripe.createCheckoutSession`; v0.31.8 non devolve a URL do Checkout e
//! sen a clave pública de Stripe non se pode montar). Por iso "Get Started"/"Subscribe"
//! abren esta mesma páxina na web de Dokploy, onde se completa o pago. O portal de cliente
//! (`createCustomerPortalSession`) si devolve a URL e ábrese no navegador, coma en Dokploy.

use std::rc::Rc;
use std::time::Duration;

use dokploy_api::routers::stripe::{self, BillingStatus, Products};
use dokploy_api::routers::{server, user};
use dokploy_api::schema::user::Member;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{dollars, nav};
use crate::components::dashboard::application::form;
use crate::components::dashboard::settings::shell;
use crate::components::icons::notification_icons::notification_icon;
use crate::components::shared::alert_block::yellow_warning;
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::progress::progress;
use crate::components::ui::switch::switch;
use crate::components::ui::{sonner, tabs};
use crate::globals::{color, radius};
use crate::router::Settings;
use crate::utils::api;

/// `calculatePrice` (legacy): $4.50 o primeiro servidor e $3.50 os seguintes; anual $45.90 / $35.70.
pub fn calculate_price(count: u32, is_annual: bool) -> f64 {
    let count = f64::from(count);
    if is_annual {
        if count <= 1. { 45.9 } else { 35.7 * count }
    } else if count <= 1. {
        4.5
    } else {
        count * 3.5
    }
}

/// `calculatePriceHobby`: $4.50/mes por servidor; anual $43.20.
pub fn calculate_price_hobby(count: u32, is_annual: bool) -> f64 {
    f64::from(count) * if is_annual { 43.2 } else { 4.5 }
}

/// `STARTUP_SERVERS_INCLUDED`
pub const STARTUP_SERVERS_INCLUDED: u32 = 3;

/// `calculatePriceStartup`: 3 servidores incluídos ($15/mes) e $4.50 cada extra; anual con 20%.
pub fn calculate_price_startup(count: u32, is_annual: bool) -> f64 {
    let (base, extra) = if is_annual { (144., 43.2) } else { (15., 4.5) };
    if count <= STARTUP_SERVERS_INCLUDED {
        base
    } else {
        base + f64::from(count - STARTUP_SERVERS_INCLUDED) * extra
    }
}

fn tier_price(tier: Tier, count: u32, is_annual: bool) -> f64 {
    match tier {
        Tier::Hobby => calculate_price_hobby(count, is_annual),
        Tier::Startup => calculate_price_startup(count, is_annual),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tier {
    Hobby,
    Startup,
}

impl Tier {
    fn value(self) -> &'static str {
        match self {
            Tier::Hobby => "hobby",
            Tier::Startup => "startup",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Tier::Hobby => "Hobby",
            Tier::Startup => "Startup",
        }
    }

    fn min(self) -> u32 {
        match self {
            Tier::Hobby => 1,
            Tier::Startup => STARTUP_SERVERS_INCLUDED,
        }
    }
}

/// `max(min, Number(value) || fallback)`
pub fn clamp_quantity(raw: &str, min: u32, fallback: u32) -> u32 {
    let n = raw.trim().parse::<f64>().ok().filter(|n| *n != 0. && n.is_finite()).map_or(fallback, |n| n as u32);
    n.max(min)
}

const HOBBY_FEATURES: [&str; 11] = [
    "Unlimited Deployments",
    "Unlimited Databases",
    "Unlimited Applications",
    "Setup 1 Server",
    "1 Organization",
    "1 User",
    "2 Environments",
    "1 Volume Backup per Application",
    "1 Backup per Database",
    "1 Scheduled Job per Application",
    "Community Support (Discord)",
];

const STARTUP_FEATURES: [&str; 10] = [
    "Setup up to 3 Servers",
    "3 Organizations",
    "Unlimited Users",
    "Unlimited Environments",
    "Unlimited Volume Backups",
    "Unlimited Database Backups",
    "Unlimited Scheduled Jobs",
    "Basic RBAC (Admin, Developer)",
    "2FA",
    "Email and Chat Support",
];

const ENTERPRISE_FEATURES: [&str; 9] = [
    "Up to Unlimited Servers",
    "Up to Unlimited Organizations",
    "Fine-grained RBAC",
    "Complete Hosting Flexibility",
    "SSO / SAML (Azure, OKTA, etc)",
    "Audit Logs",
    "MSA/SLA",
    "White Labeling",
    "Priority Support and Services",
];

const LEGACY_FEATURES: [&str; 7] = [
    "All the features of Dokploy",
    "Unlimited deployments",
    "Self-hosted on your own infrastructure",
    "Full access to all deployment features",
    "Dokploy integration",
    "Backups",
    "All Incoming features",
];

/// Un campo `NumberInput` cos botóns − e + (`setXServerQuantity`).
struct Quantity {
    input: Entity<InputState>,
    value: u32,
    min: u32,
}

pub struct ShowBilling {
    servers: Option<u32>,
    admin: Option<Member>,
    billing_status: Option<BillingStatus>,
    /// `None` = `isPending`.
    products: Option<Products>,
    hobby: Quantity,
    startup: Quantity,
    upgrade: Quantity,
    is_annual: bool,
    upgrade_tier: Option<Tier>,
    update_form_annual: bool,
    upgrading: bool,
    _subs: Vec<Subscription>,
}

impl ShowBilling {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let make = |value: u32, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).default_value(value.to_string()))
        };
        let hobby = make(1, window, cx);
        let startup = make(STARTUP_SERVERS_INCLUDED, window, cx);
        let upgrade = make(3, window, cx);
        let subs = vec![
            Self::watch(&hobby, |this| &mut this.hobby, window, cx),
            Self::watch(&startup, |this| &mut this.startup, window, cx),
            Self::watch(&upgrade, |this| &mut this.upgrade, window, cx),
        ];
        let mut this = Self {
            servers: None,
            admin: None,
            billing_status: None,
            products: None,
            hobby: Quantity { input: hobby, value: 1, min: 1 },
            startup: Quantity { input: startup, value: STARTUP_SERVERS_INCLUDED, min: STARTUP_SERVERS_INCLUDED },
            upgrade: Quantity { input: upgrade, value: 3, min: 1 },
            is_annual: false,
            upgrade_tier: None,
            update_form_annual: false,
            upgrading: false,
            _subs: subs,
        };
        this.load(cx);
        this
    }

    /// `onChange` dun `NumberInput`: garda o valor xa limitado e devólveo ao campo.
    fn watch(
        state: &Entity<InputState>,
        field: fn(&mut Self) -> &mut Quantity,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Subscription {
        cx.subscribe_in(state, window, move |this, state, e: &InputEvent, window, cx| {
            if !matches!(e, InputEvent::Change) {
                return;
            }
            let raw = state.read(cx).value().to_string();
            let q = field(this);
            q.value = clamp_quantity(&raw, q.min, q.min);
            let text = q.value.to_string();
            if raw != text {
                state.update(cx, |s, cx| s.set_value(text, window, cx));
            }
            cx.notify();
        })
    }

    fn set_quantity(&mut self, field: fn(&mut Self) -> &mut Quantity, value: u32, window: &mut Window, cx: &mut Context<Self>) {
        let q = field(self);
        q.value = value.max(q.min);
        let (input, text) = (q.input.clone(), q.value.to_string());
        input.update(cx, |s, cx| s.set_value(text, window, cx));
        cx.notify();
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let servers = api::call(cx, |c| async move { server::count(&c).await });
        let status = api::call(cx, |c| async move { stripe::get_billing_status(&c).await });
        let products = api::call(cx, |c| async move { stripe::get_products(&c).await });
        cx.spawn(async move |this, cx| {
            let (servers, status, products) = (servers.await.ok(), status.await.ok(), products.await);
            this.update(cx, |this, cx| {
                this.servers = servers;
                this.billing_status = status;
                let products = products.unwrap_or_default();
                // `useEffect`: o intervalo do formulario de cambio parte do actual.
                this.update_form_annual = products.is_annual_current;
                this.products = Some(products);
                cx.notify();
            })
            .ok();
        })
        .detach();
        self.refetch_admin(cx);
    }

    /// `utils.user.get.invalidate()`
    fn refetch_admin(&mut self, cx: &mut Context<Self>) {
        let request = api::call(cx, |c| async move { user::get(&c).await });
        cx.spawn(async move |this, cx| {
            if let Ok(admin) = request.await {
                this.update(cx, |this, cx| {
                    this.admin = Some(admin);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn refetch_products(&mut self, cx: &mut Context<Self>) {
        let request = api::call(cx, |c| async move { stripe::get_products(&c).await });
        cx.spawn(async move |this, cx| {
            if let Ok(products) = request.await {
                this.update(cx, |this, cx| {
                    this.update_form_annual = products.is_annual_current;
                    this.products = Some(products);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// `upgradeSubscription`: `is_change` é o formulario de Hobby/Startup (agarda 3 s antes de
    /// volver pedir o usuario, coma Dokploy).
    fn upgrade_subscription(&mut self, is_change: bool, cx: &mut Context<Self>) {
        let Some(tier) = self.upgrade_tier else {
            return;
        };
        let (qty, annual) = (self.upgrade.value, self.update_form_annual);
        self.upgrading = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { stripe::upgrade_subscription(&c, tier.value(), qty, annual).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            let ok = result.is_ok();
            this.update(cx, |this, cx| {
                if ok {
                    this.refetch_products(cx);
                } else {
                    this.upgrading = false;
                    sonner::error(if is_change { "Error updating subscription" } else { "Error upgrading plan" }, cx);
                }
                cx.notify();
            })
            .ok();
            if !ok {
                return;
            }
            if is_change {
                cx.background_executor().timer(Duration::from_secs(3)).await;
            }
            this.update(cx, |this, cx| {
                this.upgrading = false;
                this.refetch_admin(cx);
                this.upgrade_tier = None;
                sonner::success(
                    if is_change { "Subscription updated successfully" } else { "Plan upgraded successfully" },
                    None,
                    cx,
                );
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn open_portal(cx: &mut App) {
        let request = api::call(cx, |c| async move { stripe::create_customer_portal_session(&c).await });
        cx.spawn(async move |cx| {
            if let Ok(url) = request.await
                && !url.is_empty()
            {
                cx.update(|cx| cx.open_url(&url));
            }
        })
        .detach();
    }

    /// `handleCheckout` (ver o comentario do módulo): remata na web.
    fn checkout(cx: &mut App) {
        let url = format!("{}/dashboard/settings/billing", api::base_url(cx));
        cx.open_url(&url);
    }

    fn quantity_row(
        &self,
        id: &'static str,
        field: fn(&mut Self) -> &mut Quantity,
        q: &Quantity,
        small: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let (value, min) = (q.value, q.min);
        let size = if small { Size::IconSm } else { Size::Icon };
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                Button::new(SharedString::from(format!("{id}-minus")))
                    .variant(Variant::Outline)
                    .size(size)
                    .disabled(value <= min)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set_quantity(field, value.saturating_sub(1).max(min), window, cx)
                    }))
                    .child(icon(Lucide::Minus)),
            )
            .child(div().w_20().child(form::text_input(&q.input).when(small, |i| i.h_8())))
            .child(
                Button::new(SharedString::from(format!("{id}-plus")))
                    .variant(Variant::Outline)
                    .size(size)
                    .on_click(cx.listener(move |this, _, window, cx| this.set_quantity(field, value + 1, window, cx)))
                    .child(icon(Lucide::Plus)),
            )
    }

    fn toggle_pair(
        &self,
        id: &'static str,
        options: [(&'static str, bool); 2],
        on_select: impl Fn(&mut Self, usize) + 'static,
        cx: &mut Context<Self>,
    ) -> Div {
        let on_select = Rc::new(on_select);
        div().flex().flex_wrap().gap_2().children(options.into_iter().enumerate().map(|(i, (label, active))| {
            let on_select = on_select.clone();
            Button::new(SharedString::from(format!("{id}-{i}")))
                .variant(if active { Variant::Default } else { Variant::Outline })
                .size(Size::Sm)
                .min_w_24()
                .on_click(cx.listener(move |this, _, _, cx| {
                    on_select(this, i);
                    cx.notify();
                }))
                .child(label)
        }))
    }

    /// "Upgrade your plan" (legacy) e "Change plan or number of servers" (Hobby/Startup).
    fn plan_form(&self, is_change: bool, products: &Products, cx: &mut Context<Self>) -> Div {
        let muted = color::muted_foreground();
        let annual = self.update_form_annual;
        let servers_quantity = self.admin.as_ref().and_then(|a| a.user.servers_quantity).unwrap_or(0);
        let plural = |n: u32| if n != 1 { "s" } else { "" };
        let current_label = if products.current_plan.as_deref() == Some("startup") { "Startup" } else { "Hobby" };
        let current_annual = products.is_annual_current;
        let current_price = products
            .current_price_amount
            .map(|a| format!("{}/{}", dollars(a), if current_annual { "yr" } else { "mo" }));
        let strong = |t: String| div().font_weight(FontWeight::MEDIUM).text_color(color::foreground()).child(t);

        let mut el = div()
            .flex()
            .flex_col()
            .gap_4()
            .p_4()
            .max_w(rems(42.))
            .rounded(radius::xl())
            .border_1()
            .border_color(color::border())
            .bg(color::alpha(color::primary(), 0.05))
            .child(div().text_lg().font_weight(FontWeight::MEDIUM).child(if is_change {
                "Change plan or number of servers"
            } else {
                "Upgrade your plan"
            }));
        if is_change {
            el = el
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1()
                        .text_sm()
                        .text_color(muted)
                        .child("Your current plan:")
                        .child(strong(current_label.into()))
                        .child("·")
                        .child(strong(format!("{servers_quantity} server{}", plural(servers_quantity))))
                        .when_some(current_price.clone(), |el, p| el.child("·").child(strong(p)))
                        .child(format!("({} billing).", if current_annual { "annual" } else { "monthly" })),
                )
                .child(div().text_sm().text_color(muted).child(
                    "Add more servers, switch between Hobby and Startup, or change to annual billing (20% off). Stripe will prorate the change.",
                ));
        } else {
            el = el.child(div().text_sm().text_color(muted).child(
                "You’re on the legacy plan. Switch to Hobby or Startup (same benefits). You can also choose annual billing (20% off). Stripe will prorate the change.",
            ));
        }
        el = el
            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child("Billing interval"))
            .child(self.toggle_pair(
                if is_change { "change-interval" } else { "upgrade-interval" },
                [("Monthly", !annual), ("Annual (20% off)", annual)],
                |this, i| this.update_form_annual = i == 1,
                cx,
            ))
            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(if is_change { "Plan" } else { "New plan" }))
            .child(self.toggle_pair(
                if is_change { "change-tier" } else { "upgrade-tier" },
                [("Hobby", self.upgrade_tier == Some(Tier::Hobby)), ("Startup", self.upgrade_tier == Some(Tier::Startup))],
                |this, i| {
                    let tier = if i == 0 { Tier::Hobby } else { Tier::Startup };
                    this.upgrade_tier = Some(tier);
                    // O mínimo do contador depende do plan.
                    this.upgrade.min = tier.min();
                },
                cx,
            ));
        let Some(tier) = self.upgrade_tier else {
            return el;
        };
        let qty = self.upgrade.value;
        let price = tier_price(tier, qty, annual);
        let period = if annual { "year" } else { "month" };
        let new_plan = format!(
            "New plan: {} · {qty} server{} · {}/{} ({})",
            tier.label(),
            plural(qty),
            dollars(price),
            if annual { "yr" } else { "mo" },
            if annual { "annual" } else { "monthly" }
        );
        let current_line = if is_change {
            format!(
                "Current plan: {current_label} · {servers_quantity} server{} · {} ({})",
                plural(servers_quantity),
                current_price.unwrap_or_default(),
                if current_annual { "annual" } else { "monthly" }
            )
        } else {
            "Current plan: Legacy".to_string()
        };
        let disabled = self.upgrading || (tier == Tier::Startup && qty < STARTUP_SERVERS_INCLUDED);
        let weak = cx.entity().downgrade();
        let title = if is_change { "Confirm plan change" } else { "Confirm upgrade" };
        el.child(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .pt_1()
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(format!(
                    "Servers{}",
                    if tier == Tier::Startup { format!(" (min. {STARTUP_SERVERS_INCLUDED})") } else { String::new() }
                )))
                .child(self.quantity_row(
                    if is_change { "change-qty" } else { "upgrade-qty" },
                    |this| &mut this.upgrade,
                    &self.upgrade,
                    true,
                    cx,
                ))
                .child(div().text_sm().text_color(muted).child(format!("{} per {period}", dollars(price))))
                .child(
                    div().child(
                        Button::new(if is_change { "change-subscription" } else { "upgrade-plan" })
                            .disabled(disabled)
                            .loading(self.upgrading)
                            .on_click(move |_, window, cx| {
                                let (weak, current_line, new_plan) = (weak.clone(), current_line.clone(), new_plan.clone());
                                confirm(title, vec![current_line, new_plan], window, cx, move |_, cx| {
                                    weak.update(cx, |this, cx| this.upgrade_subscription(is_change, cx)).ok();
                                });
                            })
                            .child(match (self.upgrading, is_change) {
                                (true, true) => "Updating…",
                                (true, false) => "Upgrading…",
                                (false, true) => "Update subscription",
                                (false, false) => "Upgrade plan",
                            }),
                    ),
                ),
        )
    }

    fn feature_list(features: &[&'static str], lead: Option<&'static str>) -> Div {
        let check = || icon(Lucide::Check).flex_shrink_0().mt_0p5().text_color(color::green_500());
        div()
            .mt_5()
            .flex()
            .flex_col()
            .gap_2()
            .text_sm()
            .text_color(color::muted_foreground())
            .when_some(lead, |el, lead| {
                el.child(
                    div()
                        .flex()
                        .items_start()
                        .gap_2()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color::foreground())
                        .child(check())
                        .child(lead),
                )
            })
            .children(features.iter().map(|f| div().flex().items_start().gap_2().child(check()).child(*f)))
    }

    fn price_block(price: f64, annual: bool) -> Div {
        div()
            .mt_4()
            .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).child(format!(
                "{}/{}",
                dollars(price),
                if annual { "yr" } else { "mo" }
            )))
            .child(div().mt_0p5().text_xs().text_color(color::muted_foreground()).child(format!(
                "Add more servers as you'd like for {}",
                if annual { "$43.20/yr" } else { "$4.50/mo" }
            )))
            .when(annual, |el| {
                el.child(
                    div()
                        .mt_2()
                        .text_xs()
                        .text_color(color::muted_foreground())
                        .child(format!("{}/mo", dollars(price / 12.))),
                )
            })
    }

    fn section(highlight: bool) -> Div {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .px_5()
            .py_6()
            .rounded(px(16.))
            .border_color(if highlight { color::primary() } else { color::border() })
            .when(highlight, |el| el.border_2())
            .when(!highlight, |el| el.border_1())
    }

    fn pricing_cards(&self, can_subscribe: bool, width: f32, cx: &mut Context<Self>) -> Div {
        let annual = self.is_annual;
        let title = |t: &'static str| div().text_xl().font_weight(FontWeight::BOLD).child(t);
        let subtitle = |t: &'static str| div().mt_1().text_sm().text_color(color::muted_foreground()).child(t);

        let hobby = Self::section(false)
            .when(annual, |el| el.child(div().mb_3().child(badge(BadgeVariant::Secondary, "20% off"))))
            .child(title("Hobby"))
            .child(subtitle("Everything an individual developer needs"))
            .child(Self::price_block(calculate_price_hobby(self.hobby.value, annual), annual))
            .child(Self::feature_list(&HOBBY_FEATURES, None))
            .child(
                div()
                    .mt_6()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .when(can_subscribe, |el| {
                        el.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().text_sm().text_color(color::muted_foreground()).child("Servers:"))
                                .child(self.quantity_row("hobby-qty", |this| &mut this.hobby, &self.hobby, false, cx)),
                        )
                        .child(
                            Button::new("hobby-get-started")
                                .full_width()
                                .disabled(self.hobby.value < 1)
                                .on_click(|_, _, cx| Self::checkout(cx))
                                .child("Get Started"),
                        )
                    }),
            );

        let startup = Self::section(true)
            .child(
                div()
                    .mb_3()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(badge(BadgeVariant::Default, "Recommended"))
                    .when(annual, |el| el.child(badge(BadgeVariant::Secondary, "20% off"))),
            )
            .child(title("Startup"))
            .child(subtitle("Perfect for small to mid-size teams"))
            .child(Self::price_block(calculate_price_startup(self.startup.value, annual), annual))
            .child(Self::feature_list(&STARTUP_FEATURES, Some("All the features of Hobby, plus…")))
            .child(
                div()
                    .mt_6()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .when(can_subscribe, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(format!("Servers (min. {STARTUP_SERVERS_INCLUDED} included)")),
                                )
                                .child(self.quantity_row("startup-qty", |this| &mut this.startup, &self.startup, true, cx)),
                        )
                        .child(
                            Button::new("startup-get-started")
                                .full_width()
                                .disabled(self.startup.value < STARTUP_SERVERS_INCLUDED)
                                .on_click(|_, _, cx| Self::checkout(cx))
                                .child("Get Started"),
                        )
                    }),
            );

        let enterprise = Self::section(false)
            .child(title("Enterprise"))
            .child(subtitle("For large organizations who want more control"))
            .child(div().mt_4().text_2xl().font_weight(FontWeight::SEMIBOLD).child("Contact Sales"))
            .child(Self::feature_list(&ENTERPRISE_FEATURES, Some("All the features of Startup, plus…")))
            .child(
                div().mt_6().child(
                    Button::new("contact-sales")
                        .variant(Variant::Outline)
                        .full_width()
                        .on_click(|_, _, cx| cx.open_url("https://dokploy.com/contact"))
                        .child("Contact Sales"),
                ),
            );

        // `grid gap-6 sm:grid-cols-2 lg:grid-cols-3`
        let cols = if width >= 1024. {
            3
        } else if width >= 640. {
            2
        } else {
            1
        };
        let cards = vec![hobby, startup, enterprise];
        let mut rows = Vec::new();
        let mut it = cards.into_iter().peekable();
        while it.peek().is_some() {
            let row: Vec<Div> = it.by_ref().take(cols).collect();
            let missing = cols - row.len();
            rows.push(
                div()
                    .flex()
                    .gap_6()
                    .children(row)
                    .children((0..missing).map(|_| div().flex_1().min_w_0())),
            );
        }
        div().flex().flex_col().gap_6().children(rows)
    }

    /// Os produtos legacy (sen `hobbyProductId`/`startupProductId`).
    fn legacy_cards(&self, products: &Products, can_subscribe: bool, cx: &mut Context<Self>) -> Div {
        let annual = self.is_annual;
        let qty = self.hobby.value;
        let price = calculate_price(qty, annual);
        let visible = products
            .products
            .iter()
            .filter(|p| p.interval() == Some(if annual { "year" } else { "month" }));
        div().flex().flex_col().gap_4().children(visible.enumerate().map(|(i, product)| {
            div().child(
                div()
                    .flex()
                    .flex_col()
                    .max_w(rems(24.))
                    .px_4()
                    .py_8()
                    .rounded(px(24.))
                    .border_2()
                    .border_dashed()
                    .border_color(color::border())
                    .when(annual, |el| el.child(div().mb_4().child(badge(BadgeVariant::Default, "Recommended 🚀"))))
                    .child(if annual {
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_2xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(color::primary())
                                    .child(format!("$ {price:.2} USD")),
                            )
                            .child("|")
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(color::muted_foreground())
                                    .child(format!("$ {:.2} / Month USD", price / 12.)),
                            )
                    } else {
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color::primary())
                            .child(format!("$ {price:.2} USD"))
                    })
                    .child(div().mt_5().text_lg().font_weight(FontWeight::MEDIUM).text_color(color::primary()).child(product.name.clone()))
                    .child(div().text_sm().child(product.description.clone().unwrap_or_default()))
                    .child(
                        div().mt_4().flex().flex_col().gap_2().text_sm().children(LEGACY_FEATURES.iter().map(|f| {
                            div()
                                .flex()
                                .text_color(color::muted_foreground())
                                .child(icon(Lucide::Check))
                                .child(div().ml_4().child(*f))
                        })),
                    )
                    .child(
                        div()
                            .mt_4()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .justify_center()
                                    .text_sm()
                                    .text_color(color::muted_foreground())
                                    .child(format!("{qty} Servers")),
                            )
                            .child(self.quantity_row(
                                if i == 0 { "legacy-qty-0" } else { "legacy-qty" },
                                |this| &mut this.hobby,
                                &self.hobby,
                                false,
                                cx,
                            ))
                            .when(can_subscribe, |el| {
                                el.child(
                                    div().mt_4().child(
                                        Button::new(SharedString::from(format!("legacy-subscribe-{i}")))
                                            .full_width()
                                            .disabled(qty < 1)
                                            .on_click(|_, _, cx| Self::checkout(cx))
                                            .child("Subscribe"),
                                    ),
                                )
                            }),
                    ),
            )
        }))
    }
}

/// `<DialogAction type="default">` cunha descrición de varias liñas (a última, a nota de Stripe).
fn confirm(
    title: &'static str,
    lines: Vec<String>,
    window: &mut Window,
    cx: &mut App,
    on_confirm: impl Fn(&mut Window, &mut App) + 'static,
) {
    let on_confirm = Rc::new(on_confirm);
    window.open_alert_dialog(cx, move |alert, _, _| {
        let on_confirm = on_confirm.clone();
        let description = div()
            .flex()
            .flex_col()
            .gap_2()
            .children(
                lines
                    .iter()
                    .map(|l| div().font_weight(FontWeight::MEDIUM).text_color(color::foreground()).child(l.clone())),
            )
            .child(div().text_sm().text_color(color::muted_foreground()).child("Stripe will prorate the change."));
        alert
            .confirm()
            .title(title)
            .description(description)
            .ok_text("Confirm")
            .on_ok(move |_, window, cx| {
                on_confirm(window, cx);
                true
            })
    });
}

/// O diálogo da campá: "Invoice Notifications".
struct NotificationSettings {
    enabled: bool,
    on_change: Rc<dyn Fn(&mut App)>,
}

impl NotificationSettings {
    fn open(enabled: bool, on_change: Rc<dyn Fn(&mut App)>, window: &mut Window, cx: &mut App) {
        let view = cx.new(|_| Self { enabled, on_change });
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .w(px(448.))
                .title(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Notification Settings"))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::NORMAL)
                                .text_color(color::muted_foreground())
                                .child("Configure your billing email notifications."),
                        ),
                )
                .child(view.clone())
        });
    }

    fn toggle(&mut self, cx: &mut Context<Self>) {
        let checked = !self.enabled;
        let request = api::call(cx, move |c| async move { stripe::update_invoice_notifications(&c, checked).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.enabled = checked;
                        (this.on_change)(cx);
                        sonner::success(
                            if checked { "Invoice notifications enabled" } else { "Invoice notifications disabled" },
                            None,
                            cx,
                        );
                    }
                    Err(_) => {
                        sonner::error("Failed to update invoice notifications", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for NotificationSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .p_4()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(form::label("Invoice Notifications"))
                    .child(form::description("Receive email notifications for payments and failed charges.")),
            )
            .child(switch(
                "invoice-notifications",
                self.enabled,
                false,
                cx.listener(|this, _, _, cx| this.toggle(cx)),
            ))
    }
}

impl Render for ShowBilling {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = f32::from(window.viewport_size().width);
        let muted = color::muted_foreground();
        let admin_user = self.admin.as_ref().map(|a| a.user.clone());
        let is_enterprise_cloud = admin_user.as_ref().and_then(|u| u.is_enterprise_cloud).unwrap_or(false);
        let has_subscription = admin_user.as_ref().is_some_and(|u| u.stripe_subscription_id.is_some());
        let has_customer = admin_user.as_ref().is_some_and(|u| u.stripe_customer_id.is_some());
        let status = self.billing_status.clone();
        let subscriptions = self.products.as_ref().map_or(0, |p| p.subscriptions.len());
        let can_subscribe = !is_enterprise_cloud
            && subscriptions == 0
            && !status.as_ref().is_some_and(|s| s.is_on_trial)
            && !status.as_ref().is_some_and(|s| s.has_payment_issue);
        let max_servers = admin_user.as_ref().and_then(|u| u.servers_quantity).unwrap_or(1);
        let servers = self.servers.unwrap_or(0);
        let percentage = (servers as f32 / max_servers as f32 * 100.).min(100.);
        let products = self.products.clone();
        let use_new_pricing = products
            .as_ref()
            .is_some_and(|p| p.hobby_product_id.is_some() && p.startup_product_id.is_some());
        let current_plan = products.as_ref().and_then(|p| p.current_plan.clone());

        let bell = (has_subscription || is_enterprise_cloud).then(|| {
            let enabled = admin_user.as_ref().and_then(|u| u.send_invoice_notifications).unwrap_or(false);
            let weak = cx.entity().downgrade();
            Button::new("billing-notifications")
                .variant(Variant::Outline)
                .size(Size::Icon)
                .on_click(move |_, window, cx| {
                    let weak = weak.clone();
                    NotificationSettings::open(
                        enabled,
                        Rc::new(move |cx| {
                            weak.update(cx, |this, cx| this.refetch_admin(cx)).ok();
                        }),
                        window,
                        cx,
                    )
                })
                .child(icon(Lucide::Bell))
        });

        let mut body = div().flex().flex_col().gap_4().w_full().mt_6();

        // Plan actual.
        if !is_enterprise_cloud && let Some(plan) = status.as_ref().and_then(|s| s.plan.clone()) {
            let is_annual = status.as_ref().is_some_and(|s| s.is_annual);
            let mut plan_label = plan.clone();
            if let Some(first) = plan_label.get_mut(0..1) {
                first.make_ascii_uppercase();
            }
            body = body.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .p_4()
                    .max_w(rems(42.))
                    .rounded(radius::xl())
                    .border_1()
                    .border_color(color::border())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(icon(Lucide::CreditCard).size_5().flex_shrink_0().text_color(color::primary()))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child("Current plan"))
                                            .child(badge(BadgeVariant::Secondary, plan_label))
                                            .child(badge(BadgeVariant::Outline, if is_annual { "Annual" } else { "Monthly" })),
                                    )
                                    .child(div().text_sm().text_color(muted).child("You're subscribed and billed automatically.")),
                            ),
                    )
                    .when(has_customer, |el| {
                        el.child(
                            Button::new("manage-subscription")
                                .size(Size::Sm)
                                .variant(Variant::Secondary)
                                .on_click(|_, _, cx| Self::open_portal(cx))
                                .child("Manage Subscription"),
                        )
                    }),
            );
        }

        // Pago fallido.
        if !is_enterprise_cloud && status.as_ref().is_some_and(|s| s.has_payment_issue) && has_customer {
            body = body.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .p_4()
                    .max_w(rems(42.))
                    .rounded(radius::xl())
                    .border_1()
                    .border_color(color::alpha(color::destructive(), 0.4))
                    .bg(color::alpha(color::destructive(), 0.05))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(icon(Lucide::TriangleAlert).size_5().flex_shrink_0().text_color(color::destructive()))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).child("Payment failed"))
                                    .child(div().text_sm().text_color(muted).child(
                                        "We couldn't charge your last invoice. Update your payment method to reactivate your servers.",
                                    )),
                            ),
                    )
                    .child(
                        Button::new("update-payment-method")
                            .size(Size::Sm)
                            .on_click(|_, _, cx| Self::open_portal(cx))
                            .child("Update payment method"),
                    ),
            );
        }

        // Servidores do plan.
        if has_subscription || is_enterprise_cloud {
            let quantity = admin_user.as_ref().and_then(|u| u.servers_quantity);
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::MEDIUM).child("Servers Plan"))
                    .child(div().text_sm().text_color(muted).child(format!(
                        "You have {} server on your plan of {} servers",
                        self.servers.map(|s| s.to_string()).unwrap_or_default(),
                        quantity.map(|q| q.to_string()).unwrap_or_default()
                    )))
                    .child(div().max_w(rems(32.)).child(progress(percentage)))
                    .when(admin_user.is_some() && quantity.unwrap_or(0) <= servers, |el| {
                        el.child(yellow_warning(
                            "You have reached the maximum number of servers you can create, please upgrade your plan to add more servers.",
                            px(24.),
                        ))
                    }),
            );
        }

        if is_enterprise_cloud {
            body = body.child(
                div()
                    .flex()
                    .items_start()
                    .gap_3()
                    .p_4()
                    .max_w(rems(42.))
                    .rounded(radius::xl())
                    .border_1()
                    .border_color(color::alpha(color::primary(), 0.3))
                    .bg(color::alpha(color::primary(), 0.05))
                    .child(icon(Lucide::ShieldCheck).size_6().flex_shrink_0().mt_0p5().text_color(color::primary()))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_base().font_weight(FontWeight::SEMIBOLD).child("Enterprise Cloud Plan"))
                            .child(div().text_sm().text_color(muted).child(
                                "Your organization is on a managed Enterprise plan. Billing is handled separately — contact your account manager for any changes.",
                            ))
                            .when(has_customer, |el| {
                                el.child(
                                    div().mt_2().child(
                                        Button::new("enterprise-manage-subscription")
                                            .variant(Variant::Secondary)
                                            .on_click(|_, _, cx| Self::open_portal(cx))
                                            .child("Manage Subscription"),
                                    ),
                                )
                            }),
                    ),
            );
        }

        if let Some(p) = &products
            && !is_enterprise_cloud
            && use_new_pricing
            && subscriptions > 0
        {
            match current_plan.as_deref() {
                Some("legacy") => body = body.child(self.plan_form(false, p, cx)),
                Some("hobby") | Some("startup") => body = body.child(self.plan_form(true, p, cx)),
                _ => {}
            }
        }

        // Discord.
        body = body.child(
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .mt_4()
                .child(div().text_base().text_color(color::primary()).child("Need Help? We are here to help you."))
                .child(div().text_sm().text_color(muted).child("Join to our Discord server and we will help you."))
                .child(
                    div().child(
                        div()
                            .id("join-discord")
                            .flex()
                            .items_center()
                            .gap_2()
                            .h_10()
                            .px_4()
                            .rounded_full()
                            .bg(rgb(0x5965f2))
                            .hover(|s| s.bg(rgb(0x4a55e0)))
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(gpui_kit::white())
                            .cursor_pointer()
                            .on_click(|_, _, cx| cx.open_url("https://discord.gg/2tBnJ3jDJc"))
                            .child(notification_icon(dokploy_api::schema::notification::NotificationType::Discord, px(24.)))
                            .child("Join Discord"),
                    ),
                ),
        );

        let annual = self.is_annual;
        let weak = cx.entity().downgrade();
        let interval_tabs = tabs::tabs_list(
            "billing-interval",
            &[("monthly", "Monthly"), ("annual", "Annual (20% off)")],
            if annual { "annual" } else { "monthly" },
            move |value, _, cx| {
                let annual = value == "annual";
                weak.update(cx, |this, cx| {
                    this.is_annual = annual;
                    cx.notify();
                })
                .ok();
            },
        );
        body = match &products {
            None => body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .min_h(window.viewport_size().height * 0.1)
                    .text_base()
                    .text_color(muted)
                    .child("Loading...")
                    .child(icon(Lucide::LoaderCircle)),
            ),
            Some(_) if use_new_pricing => body
                .child(div().child(interval_tabs))
                .child(self.pricing_cards(can_subscribe, width, cx)),
            Some(p) => body.child(div().child(interval_tabs)).child(self.legacy_cards(p, can_subscribe, cx)),
        };

        shell::settings_card(
            rems(72.),
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_start()
                        .justify_between()
                        .child(shell::header(Lucide::CreditCard, "Billing", "Manage your subscription and invoices"))
                        .children(bell.map(|b| div().p_6().child(b))),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .px_6()
                        .py_4()
                        .border_t_1()
                        .border_color(color::border())
                        .child(nav(&Settings::Billing))
                        .child(body),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{calculate_price, calculate_price_hobby, calculate_price_startup, clamp_quantity};

    #[test]
    fn prices_like_dokploy() {
        assert_eq!(calculate_price(1, false), 4.5);
        assert_eq!(calculate_price(3, false), 10.5);
        assert_eq!(calculate_price(1, true), 45.9);
        assert!((calculate_price(2, true) - 71.4).abs() < 1e-9);
        assert_eq!(calculate_price_hobby(2, false), 9.);
        assert!((calculate_price_hobby(1, true) - 43.2).abs() < 1e-9);
        assert_eq!(calculate_price_startup(3, false), 15.);
        assert_eq!(calculate_price_startup(5, false), 24.);
        assert!((calculate_price_startup(4, true) - 187.2).abs() < 1e-9);
    }

    #[test]
    fn quantities_are_clamped() {
        assert_eq!(clamp_quantity("", 1, 1), 1);
        assert_eq!(clamp_quantity("0", 3, 3), 3);
        assert_eq!(clamp_quantity("7", 3, 3), 7);
        assert_eq!(clamp_quantity("abc", 1, 1), 1);
    }
}
