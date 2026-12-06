//! ≈ `components/dashboard/settings/users/change-role.tsx` (`ChangeRole`): diálogo para
//! cambiar o rol dun membro (`organization.updateMemberRole`).

use std::rc::Rc;

use dokploy_api::routers::organization;
use dokploy_api::routers::proprietary::custom_role;
use gpui_kit::component::WindowExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::settings::shell;
use crate::components::dashboard::shared::select_field;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::{form, sonner};
use crate::globals::color;
use crate::utils::api;

pub type OnDone = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct ChangeRole {
    member_id: String,
    role: Entity<select_field::State>,
    has_custom_roles: bool,
    error: Option<SharedString>,
    pending: bool,
    on_done: OnDone,
}

/// `<DropdownMenuItem>Change Role</DropdownMenuItem>` abre isto.
pub fn open(member_id: String, current_role: String, user_email: String, on_done: OnDone, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| {
        let role = select_field::state(&current_role, [("admin", "Admin"), ("member", "Member")], window, cx);
        // `api.customRole.all.useQuery(undefined, { enabled: isOpen })`
        let request = api::call(cx, |c| async move { custom_role::all(&c).await });
        let (target, current) = (role.clone(), current_role.clone());
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(roles) = request.await {
                this.update_in(cx, |this: &mut ChangeRole, window, cx| {
                    this.has_custom_roles = !roles.is_empty();
                    let mut options: Vec<(String, String)> =
                        vec![("admin".into(), "Admin".into()), ("member".into(), "Member".into())];
                    options.extend(roles.into_iter().map(|r| (r.role.clone(), r.role)));
                    select_field::set_options(&target, options, window, cx);
                    select_field::set_value(&target, &current, window, cx);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
        ChangeRole {
            member_id,
            role,
            has_custom_roles: false,
            error: None,
            pending: false,
            on_done,
        }
    });
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(512.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Change User Role"))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child("Change the role for")
                            .child(div().font_weight(FontWeight::BOLD).child(user_email.clone())),
                    ),
            )
            .child(view.clone())
    });
}

impl ChangeRole {
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let role = select_field::value(&self.role, cx);
        if role.is_empty() || self.pending {
            return;
        }
        let member_id = self.member_id.clone();
        self.pending = true;
        self.error = None;
        cx.notify();
        let request = api::call(cx, move |c| async move { organization::update_member_role(&c, &member_id, &role).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Role updated successfully", None, cx);
                        (this.on_done)(window, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        let message = shell::error_message(&err);
                        sonner::error(message.clone(), cx);
                        this.error = Some(message.into());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ChangeRole {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let strong = |t: &'static str| div().font_weight(FontWeight::BOLD).text_color(color::foreground()).child(t);
        let description = div()
            .flex()
            .flex_col()
            .text_sm()
            .text_color(color::muted_foreground())
            .child(div().flex().gap_1().child(strong("Admin:")).child("Can manage users and settings."))
            .child(div().flex().gap_1().child(strong("Member:")).child("Limited permissions, can be customized."))
            .when(self.has_custom_roles, |el| {
                el.child(div().flex().gap_1().child(strong("Custom roles:")).child("Enterprise-defined permissions."))
            })
            .child(div().text_xs().italic().child("Note: Owner role is nontransferable."));
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(form::label("Role"))
                    .child(select_field::select(&self.role, "Select a role"))
                    .child(description),
            )
            .child(
                div().flex().justify_end().child(
                    Button::new("update-role")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child("Update Role"),
                ),
            )
    }
}
