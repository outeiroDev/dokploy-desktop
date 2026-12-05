//! `/dashboard/settings/sessions` · `apps/dokploy/src/routes/dashboard/settings/sessions.tsx`

use gpui_kit::*;

use crate::components::dashboard::settings::sessions::show_sessions::ShowSessions;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| ShowSessions::new(window, cx)).into()
}
