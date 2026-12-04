//! ≈ `components/dashboard/application/deployments/refresh-token.tsx`: xera outro
//! token para o webhook (os anteriores deixan de valer).

use std::rc::Rc;

use gpui_kit::*;

use super::show_deployments::ShowDeployments;
use crate::components::dashboard::application::application_query;
use crate::components::dashboard::compose::compose_query;
use crate::components::shared::dialog_action;
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::color;

/// A icona `RefreshCcw` que abre a confirmación.
pub fn button(entity: &Entity<ShowDeployments>, cx: &App) -> Stateful<Div> {
    let weak = entity.downgrade();
    let id = entity.read(cx).id().to_string();
    let compose = entity.read(cx).kind() == "compose";
    div()
        .id("refresh-token")
        .cursor_pointer()
        .child(icon(Lucide::RefreshCcw).text_color(color::muted_foreground()))
        .on_click(move |_, window, cx| {
            let (weak, id) = (weak.clone(), id.clone());
            dialog_action::confirm(
                window,
                cx,
                "Are you absolutely sure?",
                "This action cannot be undone. This will change the refresh token and other tokens will be invalidated.",
                move |window, cx| {
                    let id = id.clone();
                    // `utils.application.one.invalidate` / `refetch()` do compose.
                    let on_done: crate::utils::Callback = Rc::new(move |_, cx| {
                        if compose {
                            let query = compose_query::get(&id, cx);
                            compose_query::refetch(&query, cx);
                        } else {
                            let query = application_query::get(&id, cx);
                            application_query::refetch(&query, cx);
                        }
                    });
                    weak.update(cx, |this, cx| this.refresh(on_done, window, cx)).ok();
                },
            );
        })
}
