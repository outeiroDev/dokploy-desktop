//! `/dashboard/settings/users` · `apps/dokploy/src/routes/dashboard/settings/users.tsx`

use gpui_kit::*;

use crate::components::shared::placeholder::Placeholder;
use crate::router::{Route, Settings};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    Placeholder::view(Route::Settings(Settings::Users), &["dashboard/settings/users", "proprietary/roles"], cx)
}
