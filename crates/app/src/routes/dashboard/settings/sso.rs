//! `/dashboard/settings/sso` · `apps/dokploy/src/routes/dashboard/settings/sso.tsx`

use gpui_kit::*;

use crate::components::shared::placeholder::Placeholder;
use crate::router::{Route, Settings};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    Placeholder::view(Route::Settings(Settings::Sso), &["proprietary/sso"], cx)
}
