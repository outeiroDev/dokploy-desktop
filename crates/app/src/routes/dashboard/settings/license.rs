//! `/dashboard/settings/license` · `apps/dokploy/src/routes/dashboard/settings/license.tsx`

use gpui_kit::*;

use crate::components::shared::placeholder::Placeholder;
use crate::router::{Route, Settings};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    Placeholder::view(Route::Settings(Settings::License), &["proprietary/license-keys"], cx)
}
