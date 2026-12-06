//! ≈ `components/dashboard/settings/billing/show-invoices.tsx` (`ShowInvoices`): as facturas
//! de Stripe (`stripe.getInvoices`); a factura e o PDF ábrense no navegador.

use chrono::{DateTime, Local};
use dokploy_api::routers::stripe::{self, Invoice};
use gpui_kit::*;

use super::format_currency;
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::table::{self, Column, Width};
use crate::globals::{color, radius};
use crate::utils::api::{self, Remote};

/// `formatDate`: `toLocaleDateString("en-US", { year, month: "short", day })` ou `-`.
pub fn format_date(timestamp: Option<i64>) -> String {
    timestamp
        .filter(|t| *t != 0)
        .and_then(|t| DateTime::from_timestamp(t, 0))
        .map(|d| d.with_timezone(&Local).format("%b %-d, %Y").to_string())
        .unwrap_or_else(|| "-".into())
}

/// `getStatusBadge`: etiqueta e variante.
pub fn status_badge(status: Option<&str>) -> (String, BadgeVariant) {
    match status {
        None => ("Unknown".into(), BadgeVariant::Secondary),
        Some("paid") => ("Paid".into(), BadgeVariant::Default),
        Some("open") => ("Open".into(), BadgeVariant::Secondary),
        Some("draft") => ("Draft".into(), BadgeVariant::Secondary),
        Some("void") => ("Void".into(), BadgeVariant::Destructive),
        Some("uncollectible") => ("Uncollectible".into(), BadgeVariant::Destructive),
        Some(other) => (other.to_string(), BadgeVariant::Secondary),
    }
}

const COLUMNS: [Column; 6] = [
    Column::plain("Invoice", Width::Flex(1.2)),
    Column::plain("Date", Width::Flex(1.)),
    Column::plain("Due Date", Width::Flex(1.)),
    Column::plain("Amount", Width::Flex(1.)),
    Column::plain("Status", Width::Flex(1.)),
    Column::plain("Actions", Width::Fixed(120.)).right(),
];

pub struct ShowInvoices {
    invoices: Remote<Vec<Invoice>>,
}

impl ShowInvoices {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let request = api::call(cx, |c| async move { stripe::get_invoices(&c).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.invoices = result.into();
                cx.notify();
            })
            .ok();
        })
        .detach();
        Self { invoices: Remote::Loading }
    }
}

fn link_button(id: SharedString, glyph: Lucide, url: String) -> Button {
    Button::new(id)
        .variant(Variant::Outline)
        .size(Size::Sm)
        .on_click(move |_, _, cx| cx.open_url(&url))
        .child(icon(glyph))
}

impl Render for ShowInvoices {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let min_h = window.viewport_size().height * 0.2;
        let muted = color::muted_foreground();
        let invoices = match &self.invoices {
            Remote::Loading => {
                return div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .min_h(min_h)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .text_base()
                            .text_color(muted)
                            .child("Loading invoices...")
                            .child(icon(Lucide::LoaderCircle)),
                    )
                    .into_any_element();
            }
            // `getInvoices` devolve `[]` cando Stripe falla: un erro de rede trátase igual.
            Remote::Failed(_) => Vec::new(),
            Remote::Ready(list) => list.clone(),
        };
        if invoices.is_empty() {
            return div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .min_h(min_h)
                .child(icon(Lucide::FileText).size_12().text_color(muted))
                .child(div().text_base().text_color(muted).child("No invoices found"))
                .child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child("Your invoices will appear here once you have a subscription"),
                )
                .into_any_element();
        }
        let count = invoices.len();
        let header = table::column_header(
            &COLUMNS,
            COLUMNS
                .iter()
                .map(|c| div().child(c.title).into_any_element())
                .collect(),
        );
        let rows = invoices.into_iter().enumerate().map(|(i, invoice)| {
            let number = invoice
                .number
                .clone()
                .unwrap_or_else(|| invoice.id.chars().take(12).collect());
            let (label, variant) = status_badge(invoice.status.as_deref());
            let mut actions = div().flex().justify_end().gap_2();
            if let Some(url) = invoice.hosted_invoice_url.clone().filter(|u| !u.is_empty()) {
                actions = actions.child(link_button(format!("invoice-open-{i}").into(), Lucide::ExternalLink, url));
            }
            if let Some(url) = invoice.invoice_pdf.clone().filter(|u| !u.is_empty()) {
                actions = actions.child(link_button(format!("invoice-pdf-{i}").into(), Lucide::Download, url));
            }
            table::column_row(
                ("invoice-row", i),
                &COLUMNS,
                vec![
                    div().font_weight(FontWeight::MEDIUM).child(number).into_any_element(),
                    div().child(format_date(invoice.created)).into_any_element(),
                    div().child(format_date(invoice.due_date)).into_any_element(),
                    div()
                        .child(format_currency(invoice.amount_due as f64 / 100., &invoice.currency))
                        .into_any_element(),
                    badge(variant, label).into_any_element(),
                    actions.into_any_element(),
                ],
                i + 1 == count,
            )
        });
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .rounded(radius::md())
                    .border_1()
                    .border_color(color::border())
                    .child(header)
                    .children(rows),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{format_date, status_badge};

    #[test]
    fn dates_and_statuses() {
        assert_eq!(format_date(None), "-");
        assert!(format_date(Some(1_767_225_600)).contains("2026") || format_date(Some(1_767_225_600)).contains("2025"));
        assert_eq!(status_badge(Some("paid")).0, "Paid");
        assert_eq!(status_badge(Some("weird")).0, "weird");
        assert_eq!(status_badge(None).0, "Unknown");
    }
}
