//! `apps/dokploy/server/api/routers/stripe.ts`
//!
//! As saídas son as de v0.31.8 (`getBillingStatus` → `BillingStatus` de
//! `server/utils/billing.ts`; `getProducts` co produto de Stripe tal cal).

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Client, Result};

/// `stripe.canCreateMoreServers` (fóra de cloud sempre `true`).
pub async fn can_create_more_servers(client: &Client) -> Result<bool> {
    client.query("stripe.canCreateMoreServers").await
}

/// `BillingStatus` (só os campos que usa `ShowBilling`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BillingStatus {
    /// `"legacy" | "hobby" | "startup"` ou `null`.
    pub plan: Option<String>,
    pub is_on_trial: bool,
    pub has_payment_issue: bool,
    pub is_annual: bool,
}

/// `stripe.getBillingStatus`
pub async fn get_billing_status(client: &Client) -> Result<BillingStatus> {
    client.query("stripe.getBillingStatus").await
}

/// Un `Stripe.Product` con `default_price` expandido (o que le a UI).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Product {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub default_price: Option<ProductPrice>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ProductPrice {
    pub recurring: Option<Recurring>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Recurring {
    /// `"month" | "year"`
    pub interval: String,
}

impl Product {
    /// `product?.default_price?.recurring?.interval`
    pub fn interval(&self) -> Option<&str> {
        self.default_price.as_ref()?.recurring.as_ref().map(|r| r.interval.as_str())
    }
}

/// `stripe.getProducts`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Products {
    pub products: Vec<Product>,
    /// As subscricións activas (só interesa cantas hai).
    pub subscriptions: Vec<Value>,
    pub hobby_product_id: Option<String>,
    pub startup_product_id: Option<String>,
    /// `"legacy" | "hobby" | "startup"` ou `null`.
    pub current_plan: Option<String>,
    pub is_annual_current: bool,
    pub current_price_amount: Option<f64>,
}

pub async fn get_products(client: &Client) -> Result<Products> {
    client.query("stripe.getProducts").await
}

/// `stripe.createCustomerPortalSession`: a URL do portal de Stripe (`""` se falla).
pub async fn create_customer_portal_session(client: &Client) -> Result<String> {
    #[derive(Deserialize)]
    struct Session {
        url: String,
    }
    client
        .mutate::<_, Session>("stripe.createCustomerPortalSession", &serde_json::Map::new())
        .await
        .map(|s| s.url)
}

/// `stripe.upgradeSubscription` (`tier`: `"hobby" | "startup"`).
pub async fn upgrade_subscription(client: &Client, tier: &str, server_quantity: u32, is_annual: bool) -> Result<()> {
    client
        .mutate::<_, Value>(
            "stripe.upgradeSubscription",
            &json!({ "tier": tier, "serverQuantity": server_quantity, "isAnnual": is_annual }),
        )
        .await
        .map(drop)
}

/// `stripe.updateInvoiceNotifications`
pub async fn update_invoice_notifications(client: &Client, enabled: bool) -> Result<()> {
    client
        .mutate::<_, Value>("stripe.updateInvoiceNotifications", &json!({ "enabled": enabled }))
        .await
        .map(drop)
}

/// Unha factura de `stripe.getInvoices`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Invoice {
    pub id: String,
    pub number: Option<String>,
    pub status: Option<String>,
    pub amount_due: i64,
    pub amount_paid: i64,
    pub currency: String,
    /// Segundos Unix.
    pub created: Option<i64>,
    pub due_date: Option<i64>,
    pub hosted_invoice_url: Option<String>,
    pub invoice_pdf: Option<String>,
}

pub async fn get_invoices(client: &Client) -> Result<Vec<Invoice>> {
    client.query("stripe.getInvoices").await
}
