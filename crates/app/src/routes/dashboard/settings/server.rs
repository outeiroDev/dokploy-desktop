//! `/dashboard/settings/server` · `apps/dokploy/src/routes/dashboard/settings/server.tsx`

use gpui_kit::*;

use crate::components::shared::placeholder::Placeholder;
use crate::router::{Route, Settings};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    Placeholder::view(Route::Settings(Settings::Server), &["dashboard/settings", "dashboard/database/backups"], cx)
}
