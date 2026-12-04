//! `/dashboard/settings/dns/$dnsProviderId`
//! · `apps/dokploy/src/routes/dashboard/settings/dns/$dnsProviderId/index.tsx`

use gpui_kit::*;

use crate::components::shared::placeholder::Placeholder;
use crate::router::{Route, Settings};

pub fn page(dns_provider_id: &str, _: &mut Window, cx: &mut App) -> AnyView {
    let route = Route::Settings(Settings::DnsProvider {
        dns_provider_id: dns_provider_id.to_string(),
    });
    Placeholder::view(route, &["dashboard/settings/dns"], cx)
}
