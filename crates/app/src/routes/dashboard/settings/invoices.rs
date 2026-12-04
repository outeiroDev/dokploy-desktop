//! `/dashboard/settings/invoices` · `apps/dokploy/src/routes/dashboard/settings/invoices.tsx`

use gpui_kit::*;

use crate::components::shared::placeholder::Placeholder;
use crate::router::{Route, Settings};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    Placeholder::view(Route::Settings(Settings::Invoices), &["dashboard/settings/billing"], cx)
}
