//! `/dashboard/settings/billing` · `apps/dokploy/src/routes/dashboard/settings/billing.tsx`

use gpui_kit::*;

use crate::components::shared::placeholder::Placeholder;
use crate::router::{Route, Settings};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    Placeholder::view(Route::Settings(Settings::Billing), &["dashboard/settings/billing"], cx)
}
