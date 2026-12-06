//! `/dashboard/settings/tags` · `apps/dokploy/src/routes/dashboard/settings/tags.tsx`
//!
//! `beforeLoad`: sen `tag.read` volve a Home. A páxina só pinta `TagManager`
//! (`flex flex-col gap-4 w-full`); o layout de settings vai por fóra.

use dokploy_api::routers::user;
use gpui_kit::*;

use crate::components::dashboard::settings::tags::tag_manager::TagManager;
use crate::router::{self, Route};
use crate::utils::api;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| TagsPage::new(window, cx)).into()
}

struct TagsPage {
    tags: Entity<TagManager>,
    _before_load: Task<()>,
}

impl TagsPage {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let permissions = api::call(cx, |c| async move { user::get_permissions(&c).await });
        let before_load = cx.spawn_in(window, async move |this, cx| {
            // `if (permissions && !permissions.tag.read)`: se falla a query, quédase.
            if let Ok(p) = permissions.await
                && !p.can("tag", "read")
            {
                this.update_in(cx, |_, window, cx| router::navigate(Route::Home, window, cx)).ok();
            }
        });
        Self {
            tags: cx.new(TagManager::new),
            _before_load: before_load,
        }
    }
}

impl Render for TagsPage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().gap_4().w_full().child(self.tags.clone())
    }
}
