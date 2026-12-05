//! `/dashboard/settings/registry` · `apps/dokploy/src/routes/dashboard/settings/registry.tsx`
//!
//! Dokploy redirixe a `/` aos membros; aquí o menú xa o agocha e o servidor responde
//! FORBIDDEN, que se mostra como lista baleira.

use gpui_kit::*;

use crate::components::dashboard::settings::cluster::registry::show_registry::ShowRegistry;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| Page { registry: cx.new(ShowRegistry::new) }).into()
}

struct Page {
    registry: Entity<ShowRegistry>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // `flex flex-col gap-4 w-full`
        div().flex().flex_col().gap_4().w_full().child(self.registry.clone())
    }
}
