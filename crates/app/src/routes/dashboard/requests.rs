//! `/dashboard/requests` · `apps/dokploy/src/routes/dashboard/requests.tsx`
//!
//! En Dokploy Cloud redirixe a Home (`beforeLoad`).

use gpui_kit::*;

use crate::components::dashboard::requests::show_requests::ShowRequests;
use crate::utils::session;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    if session::session(cx).read(cx).is_cloud {
        return super::home::page(window, cx);
    }
    cx.new(|cx| ShowRequests::new(window, cx)).into()
}
