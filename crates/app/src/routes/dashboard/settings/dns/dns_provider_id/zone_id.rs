//! `/dashboard/settings/dns/$dnsProviderId/$zoneId`
//! · `apps/dokploy/src/routes/dashboard/settings/dns/$dnsProviderId/$zoneId.tsx`
//!
//! `beforeLoad` coma `/dashboard/settings/dns`; pinta `ShowDnsRecords`.

use gpui_kit::*;

use super::super::before_load;
use crate::components::dashboard::settings::dns::show_dns_records::ShowDnsRecords;

pub fn page(dns_provider_id: &str, zone_id: &str, window: &mut Window, cx: &mut App) -> AnyView {
    let (id, zone) = (dns_provider_id.to_string(), zone_id.to_string());
    cx.new(|cx| Page {
        records: cx.new(|cx| ShowDnsRecords::new(id, zone, window, cx)),
        _before_load: before_load(window, cx),
    })
    .into()
}

struct Page {
    records: Entity<ShowDnsRecords>,
    _before_load: Task<()>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.records.clone()
    }
}
