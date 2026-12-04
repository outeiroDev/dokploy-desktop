//! `/dashboard/settings/profile` · `apps/dokploy/src/routes/dashboard/settings/profile.tsx`

use gpui_kit::*;

use crate::components::shared::placeholder::Placeholder;
use crate::router::{Route, Settings};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    Placeholder::view(Route::Settings(Settings::Profile), &["dashboard/settings/profile", "dashboard/settings/api", "dashboard/settings/linking-account", "dashboard/settings/ownership"], cx)
}
