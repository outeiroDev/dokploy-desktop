//! `/dashboard/settings/dns/$dnsProviderId`
//! · `apps/dokploy/src/routes/dashboard/settings/dns/$dnsProviderId/index.tsx`
//!
//! `beforeLoad` coma `/dashboard/settings/dns`; pinta `ShowDnsZones`.

use gpui_kit::*;

use super::super::before_load;
use crate::components::dashboard::settings::dns::show_dns_zones::ShowDnsZones;

pub fn page(dns_provider_id: &str, window: &mut Window, cx: &mut App) -> AnyView {
    let id = dns_provider_id.to_string();
    cx.new(|cx| Page {
        zones: cx.new(|cx| ShowDnsZones::new(id, cx)),
        _before_load: before_load(window, cx),
    })
    .into()
}

struct Page {
    zones: Entity<ShowDnsZones>,
    _before_load: Task<()>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.zones.clone()
    }
}
