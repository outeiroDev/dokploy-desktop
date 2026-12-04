//! `/dashboard/settings/logs-and-metrics` · `apps/dokploy/src/routes/dashboard/settings/logs-and-metrics.tsx`

use gpui_kit::*;

use crate::components::shared::placeholder::Placeholder;
use crate::router::{Route, Settings};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    Placeholder::view(Route::Settings(Settings::LogsAndMetrics), &["dashboard/settings/logs-and-metrics"], cx)
}
