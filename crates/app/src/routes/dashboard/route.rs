//! `/dashboard` (layout) · `apps/dokploy/src/routes/dashboard/route.tsx`
//! → `components/layouts/dashboard-layout.tsx` → `components/layouts/side.tsx` (`Page`).
//!
//! `<Sidebar>` + `<SidebarInset>`: cabeceira (fóra de proxectos) e o contido con `p-4 pt-0`.

use gpui_kit::*;

use crate::components::layouts::side;
use crate::components::shared::breadcrumb_sidebar::{BreadcrumbSidebar, Entry};
use crate::globals::{FONT_SANS, color};
use crate::router::Router;
use crate::utils::session;

pub fn layout(router: &mut Router, _: &mut Window, cx: &mut Context<Router>) -> impl IntoElement {
    // `<Toaster />` (sonner): créase antes de ler a sesión (precisa `&mut App`).
    let toaster = crate::components::ui::sonner::toaster(cx);
    let session = session::session(cx).read(cx);
    let collapsed = !router.sidebar_open;
    let current = router.current().clone();

    // `{!includesProjects && <header>…<BreadcrumbLink>{activeItem?.title}</…>}`
    let header = current.has_layout_header().then(|| {
        let list = side::active_item(&current, session)
            .map(|item| vec![Entry::link(item.title, (item.route)())])
            .unwrap_or_default();
        BreadcrumbSidebar::new(list)
    });

    div()
        .flex()
        .size_full()
        .bg(color::background())
        .text_color(color::foreground())
        .font_family(FONT_SANS)
        .child(side::sidebar(&current, collapsed, session))
        // SidebarInset
        .child(
            div()
                .id("sidebar-inset")
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_y_scroll()
                .bg(color::background())
                .children(header)
                .child(div().flex().flex_col().w_full().p_4().pt_0().child(router.page())),
        )
        .child(toaster)
}
