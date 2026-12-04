//! `/dashboard/settings/secrets` · `apps/dokploy/src/routes/dashboard/settings/secrets.tsx`

use gpui_kit::*;

use crate::components::shared::placeholder::Placeholder;
use crate::router::{Route, Settings};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    Placeholder::view(Route::Settings(Settings::Secrets), &["dashboard/settings/vault"], cx)
}
