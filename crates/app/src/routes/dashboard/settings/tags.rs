//! `/dashboard/settings/tags` · `apps/dokploy/src/routes/dashboard/settings/tags.tsx`

use gpui_kit::*;

use crate::components::shared::placeholder::Placeholder;
use crate::router::{Route, Settings};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    Placeholder::view(Route::Settings(Settings::Tags), &["dashboard/settings/tags"], cx)
}
