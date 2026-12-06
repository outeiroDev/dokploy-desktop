//! `/dashboard/settings/dns` · `apps/dokploy/src/routes/dashboard/settings/dns/index.tsx`
//!
//! `beforeLoad`: un `member` (ou se `user.get` falla) volve a Home. A páxina só pinta
//! `ShowDnsProviders`.

use gpui_kit::*;

use super::before_load;
use crate::components::dashboard::settings::dns::show_dns_providers::ShowDnsProviders;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| Page::new(window, cx)).into()
}

struct Page {
    providers: Entity<ShowDnsProviders>,
    _before_load: Task<()>,
}

impl Page {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            providers: cx.new(ShowDnsProviders::new),
            _before_load: before_load(window, cx),
        }
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.providers.clone()
    }
}
