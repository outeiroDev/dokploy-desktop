//! `/dashboard/traefik` · `apps/dokploy/src/routes/dashboard/traefik.tsx`

use std::rc::Rc;

use gpui_kit::*;

use crate::components::dashboard::file_system::show_traefik_system::ShowTraefikSystem;
use crate::components::compat_sst::server_filter::ServerFilter;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    ServerFilter::view(
        Rc::new(|server_id, _, cx| cx.new(|cx| ShowTraefikSystem::new(server_id, cx)).into()),
        window,
        cx,
    )
}
