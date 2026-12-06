//! `/dashboard/settings/invoices` · `apps/dokploy/src/routes/dashboard/settings/invoices.tsx`
//!
//! Mesmo `beforeLoad` que `billing` (só cloud e owner).

use gpui_kit::*;

use crate::components::dashboard::settings::billing::show_billing_invoices::ShowBillingInvoices;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    super::billing::guard(window, cx, |_, cx| cx.new(ShowBillingInvoices::new).into())
}
