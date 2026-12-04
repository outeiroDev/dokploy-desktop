//! `/dashboard/projects` · `apps/dokploy/src/routes/dashboard/projects.tsx`

use gpui_kit::*;

use crate::components::dashboard::projects::show::ShowProjects;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| ShowProjects::new(window, cx)).into()
}
