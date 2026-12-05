//! `/dashboard/settings/notifications` · `apps/dokploy/src/routes/dashboard/settings/notifications.tsx`
//!
//! Dokploy redirixe a `/` aos `member`; aquí o menú xa o agocha (`isEnabled`) e o
//! servidor responde FORBIDDEN, que se mostra como lista baleira.

use gpui_kit::*;

use crate::components::dashboard::settings::notifications::show_notifications::ShowNotifications;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| ShowNotifications::new(window, cx)).into()
}
