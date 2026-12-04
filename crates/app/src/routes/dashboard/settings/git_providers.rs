//! `/dashboard/settings/git-providers` · `apps/dokploy/src/routes/dashboard/settings/git-providers.tsx`

use gpui_kit::*;

use crate::components::shared::placeholder::Placeholder;
use crate::router::{Route, Settings};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    Placeholder::view(Route::Settings(Settings::GitProviders), &["dashboard/settings/git"], cx)
}
