//! `/dashboard/settings/servers` · `apps/dokploy/src/routes/dashboard/settings/servers.tsx`

use gpui_kit::*;

use crate::components::shared::placeholder::Placeholder;
use crate::router::{Route, Settings};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    Placeholder::view(Route::Settings(Settings::Servers), &["dashboard/settings/servers"], cx)
}
