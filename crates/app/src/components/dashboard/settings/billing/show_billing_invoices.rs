//! ≈ `components/dashboard/settings/billing/show-billing-invoices.tsx`
//! (`ShowBillingInvoices`): a tarxeta "Billing" coa navegación e `ShowInvoices`.

use gpui_kit::*;

use super::nav;
use super::show_invoices::ShowInvoices;
use crate::components::dashboard::settings::shell;
use crate::components::ui::icon::Lucide;
use crate::globals::color;
use crate::router::Settings;

pub struct ShowBillingInvoices {
    invoices: Entity<ShowInvoices>,
}

impl ShowBillingInvoices {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self { invoices: cx.new(ShowInvoices::new) }
    }
}

impl Render for ShowBillingInvoices {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        shell::settings_card(
            shell::max_w_5xl(),
            div()
                .flex()
                .flex_col()
                .child(shell::header(Lucide::CreditCard, "Billing", "Manage your subscription and invoices"))
                // `CardContent className="px-3 sm:px-6 space-y-4 py-4 border-t"`
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .px_6()
                        .py_4()
                        .border_t_1()
                        .border_color(color::border())
                        .child(nav(&Settings::Invoices))
                        .child(div().mt_6().child(self.invoices.clone())),
                ),
        )
    }
}
