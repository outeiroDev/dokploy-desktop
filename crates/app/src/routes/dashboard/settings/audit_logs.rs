//! `/dashboard/settings/audit-logs` · `apps/dokploy/src/routes/dashboard/settings/audit-logs.tsx`

use gpui_kit::*;

use crate::components::shared::placeholder::Placeholder;
use crate::router::{Route, Settings};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    Placeholder::view(Route::Settings(Settings::AuditLogs), &["proprietary/audit-logs"], cx)
}
