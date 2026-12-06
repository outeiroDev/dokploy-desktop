//! ≈ `components/dashboard/settings/billing` (só Dokploy Cloud).
//!
//! As tres pantallas repiten o mesmo `navigationItems` + `<nav>`: aquí está unha vez
//! (`nav`). As URL de Stripe (portal, checkout de servidores, facturas) ábrense no navegador.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::icon::{Lucide, icon};
use crate::globals::color;
use crate::router::{self, Route, Settings};

pub mod show_billing;
pub mod show_billing_invoices;
pub mod show_cloud_servers;
pub mod show_invoices;

/// `navigationItems`
const NAVIGATION_ITEMS: [(&str, Settings, Lucide); 3] = [
    ("Subscription", Settings::Billing, Lucide::CreditCard),
    ("Cloud Servers", Settings::CloudServers, Lucide::Server),
    ("Invoices", Settings::Invoices, Lucide::FileText),
];

/// `<nav className="flex space-x-2 border-b">` coas tres ligazóns; `active` é a páxina actual.
pub fn nav(active: &Settings) -> Div {
    div()
        .flex()
        .gap_2()
        .border_b_1()
        .border_color(color::border())
        .children(NAVIGATION_ITEMS.into_iter().map(|(name, target, glyph)| {
            let is_active = &target == active;
            div()
                .id(SharedString::from(format!("billing-nav-{name}")))
                .flex()
                .items_center()
                .gap_2()
                .px_4()
                .py_2()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .border_b_2()
                .cursor_pointer()
                .when(is_active, |el| el.border_color(color::primary()).text_color(color::primary()))
                .when(!is_active, |el| {
                    el.border_color(transparent_black())
                        .text_color(color::muted_foreground())
                        .hover(|s| s.text_color(color::primary()).border_color(color::muted()))
                })
                .on_click(move |_, window, cx| router::navigate(Route::Settings(target.clone()), window, cx))
                .child(icon(glyph))
                .child(name)
        }))
}

/// `$X.XX` con dous decimais (`toFixed(2)`).
pub fn dollars(amount: f64) -> String {
    format!("${amount:.2}")
}

/// Moedas sen decimais en `Intl.NumberFormat` (e en Stripe).
const ZERO_DECIMAL: [&str; 16] = [
    "bif", "clp", "djf", "gnf", "jpy", "kmf", "krw", "mga", "pyg", "rwf", "ugx", "vnd", "vuv", "xaf", "xof", "xpf",
];

/// `resolvedOptions().maximumFractionDigits` dunha moeda.
pub fn currency_digits(currency: &str) -> usize {
    if ZERO_DECIMAL.contains(&currency.to_lowercase().as_str()) { 0 } else { 2 }
}

/// `new Intl.NumberFormat("en-US", { style: "currency", currency }).format(amount)`:
/// símbolo para USD/EUR/GBP/JPY, código e espazo para o resto; miles con coma.
pub fn format_currency(amount: f64, currency: &str) -> String {
    let code = currency.to_uppercase();
    let digits = currency_digits(currency);
    let text = format!("{:.*}", digits, amount.abs());
    let (int, frac) = text.split_once('.').map_or((text.as_str(), None), |(i, f)| (i, Some(f)));
    let mut grouped = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    let number = match frac {
        Some(f) => format!("{grouped}.{f}"),
        None => grouped,
    };
    let prefix = match code.as_str() {
        "USD" => "$".to_string(),
        "EUR" => "€".to_string(),
        "GBP" => "£".to_string(),
        "JPY" => "¥".to_string(),
        _ => format!("{code}\u{a0}"),
    };
    format!("{}{prefix}{number}", if amount < 0. { "-" } else { "" })
}

/// `formatMoney` de `show-cloud-servers.tsx`: céntimos (ou unidades se a moeda non ten decimais).
pub fn format_money(amount: i64, currency: &str) -> String {
    format_currency(amount as f64 / 10f64.powi(currency_digits(currency) as i32), currency)
}

#[cfg(test)]
mod tests {
    use super::{format_currency, format_money};

    #[test]
    fn currency_like_intl_en_us() {
        assert_eq!(format_currency(1234.5, "usd"), "$1,234.50");
        assert_eq!(format_currency(9.99, "eur"), "€9.99");
        assert_eq!(format_currency(5., "brl"), "BRL\u{a0}5.00");
        assert_eq!(format_money(1999, "usd"), "$19.99");
        assert_eq!(format_money(500, "jpy"), "¥500");
    }
}
