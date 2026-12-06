//! `/dashboard/settings/cloud-servers` · `apps/dokploy/src/routes/dashboard/settings/cloud-servers.tsx`
//!
//! Mesmo `beforeLoad` que `billing` (só cloud e owner). O `?checkout=success|cancelled`
//! co que volve Stripe chega á web, non á app: aquí non se le.

use gpui_kit::*;

use crate::components::dashboard::settings::billing::show_cloud_servers::ShowCloudServers;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    super::billing::guard(window, cx, |_, cx| cx.new(ShowCloudServers::new).into())
}
