//! `/dashboard/settings/dns` · `apps/dokploy/src/routes/dashboard/settings/dns/index.tsx`

use gpui_kit::*;

use crate::components::shared::placeholder::Placeholder;
use crate::router::{Route, Settings};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    Placeholder::view(Route::Settings(Settings::Dns), &["dashboard/settings/dns"], cx)
}
