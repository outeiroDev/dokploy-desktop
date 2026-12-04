//! `/dashboard/settings/sessions` · `apps/dokploy/src/routes/dashboard/settings/sessions.tsx`

use gpui_kit::*;

use crate::components::shared::placeholder::Placeholder;
use crate::router::{Route, Settings};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    Placeholder::view(Route::Settings(Settings::Sessions), &["dashboard/settings/sessions"], cx)
}
