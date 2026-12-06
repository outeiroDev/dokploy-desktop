//! `/dashboard/settings/ai` · `apps/dokploy/src/routes/dashboard/settings/ai.tsx`
//!
//! `beforeLoad`: os membros (`role === "member"`, tamén se falla `user.get`) van a "/".
//! A páxina só pinta `AiForm` (`flex flex-col gap-4 w-full`).

use dokploy_api::routers::user;
use gpui_kit::*;

use crate::components::dashboard::settings::ai_form::AiForm;
use crate::router::{self, Route};
use crate::utils::api;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| AiPage::new(window, cx)).into()
}

struct AiPage {
    form: Entity<AiForm>,
    _before_load: Task<()>,
}

impl AiPage {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let auth = api::call(cx, |c| async move { user::get(&c).await });
        let before_load = cx.spawn_in(window, async move |this, cx| {
            let role = auth.await.map(|a| a.role).unwrap_or_else(|_| "member".into());
            if role == "member" {
                this.update_in(cx, |_, window, cx| router::navigate(Route::Home, window, cx)).ok();
            }
        });
        Self {
            form: cx.new(AiForm::new),
            _before_load: before_load,
        }
    }
}

impl Render for AiPage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().gap_4().w_full().child(self.form.clone())
    }
}
