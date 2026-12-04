//! `/dashboard/settings/cloud-servers` · `apps/dokploy/src/routes/dashboard/settings/cloud-servers.tsx`

use gpui_kit::*;

use crate::components::shared::placeholder::Placeholder;
use crate::router::{Route, Settings};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    Placeholder::view(Route::Settings(Settings::CloudServers), &["dashboard/settings/billing"], cx)
}
