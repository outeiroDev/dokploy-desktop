//! `/dashboard/settings/ai` · `apps/dokploy/src/routes/dashboard/settings/ai.tsx`

use gpui_kit::*;

use crate::components::shared::placeholder::Placeholder;
use crate::router::{Route, Settings};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    Placeholder::view(Route::Settings(Settings::Ai), &["dashboard/settings"], cx)
}
