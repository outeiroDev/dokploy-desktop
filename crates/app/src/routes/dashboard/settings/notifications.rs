//! `/dashboard/settings/notifications` · `apps/dokploy/src/routes/dashboard/settings/notifications.tsx`

use gpui_kit::*;

use crate::components::shared::placeholder::Placeholder;
use crate::router::{Route, Settings};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    Placeholder::view(Route::Settings(Settings::Notifications), &["dashboard/settings/notifications"], cx)
}
