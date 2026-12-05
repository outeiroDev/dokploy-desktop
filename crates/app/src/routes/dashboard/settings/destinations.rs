//! `/dashboard/settings/destinations` · `apps/dokploy/src/routes/dashboard/settings/destinations.tsx`
//!
//! Dokploy redirixe a `/` aos membros; aquí o menú xa o agocha e o servidor responde
//! FORBIDDEN, que se mostra como lista baleira.

use gpui_kit::*;

use crate::components::dashboard::settings::destination::show_destinations::ShowDestinations;

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| Page { destinations: cx.new(ShowDestinations::new) }).into()
}

struct Page {
    destinations: Entity<ShowDestinations>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // `flex flex-col gap-4 w-full`
        div().flex().flex_col().gap_4().w_full().child(self.destinations.clone())
    }
}
