//! ≈ `components/dashboard/settings/users/project-assignments/remove-user-dialog.tsx`
//! (`RemoveUserDialog`) en self-hosted: "Delete user" con `user.remove`.
//!
//! Pendente: a árbore do que ten asignado o usuario (`ResourceTree`/`ResourceActions`, que
//! comparte con `ShowProjectAssignments`) e o aviso dos git providers. En cloud, "Unlink
//! User" usa `authClient.organization.removeMember` (better-auth, só con cookie): non se ofrece.

use std::rc::Rc;

use dokploy_api::routers::user;
use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use crate::components::dashboard::settings::shell;
use crate::components::dashboard::shared::form;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::sonner;
use crate::utils::api;

pub type OnDone = Rc<dyn Fn(&mut Window, &mut App)>;

struct RemoveUserDialog {
    user_id: String,
    removing: bool,
    on_done: OnDone,
}

pub fn open(user_id: String, email: String, on_done: OnDone, window: &mut Window, cx: &mut App) {
    let view = cx.new(|_| RemoveUserDialog {
        user_id,
        removing: false,
        on_done,
    });
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(768.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(format!("Delete {email}")))
                    .child(form::description("Are you sure you want to delete this user?")),
            )
            .child(view.clone())
    });
}

impl RemoveUserDialog {
    fn remove(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let user_id = self.user_id.clone();
        self.removing = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { user::remove(&c, &user_id).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.removing = false;
                match result {
                    Ok(()) => {
                        sonner::success("User deleted successfully", None, cx);
                        (this.on_done)(window, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        sonner::error(shell::error_message(&err), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for RemoveUserDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .justify_end()
            .gap_2()
            .child(
                Button::new("cancel-remove-user")
                    .variant(Variant::Outline)
                    .on_click(|_, window, cx| window.close_dialog(cx))
                    .child("Cancel"),
            )
            .child(
                Button::new("confirm-remove-user")
                    .variant(Variant::Destructive)
                    .loading(self.removing)
                    .on_click(cx.listener(|this, _, window, cx| this.remove(window, cx)))
                    .child("Delete user"),
            )
    }
}
