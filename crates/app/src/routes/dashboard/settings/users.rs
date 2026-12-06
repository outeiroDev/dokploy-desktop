//! `/dashboard/settings/users` · `apps/dokploy/src/routes/dashboard/settings/users.tsx`
//!
//! Sen `member.read` redirixe a Home (`beforeLoad`).
//!
//! Canary pinta tamén `ShowProjectAssignments`
//! (`components/dashboard/settings/users/project-assignments`), pero depende de
//! `project.reassign`, que non existe en Dokploy v0.31.8 (nin o compoñente nin a ruta):
//! séguese a páxina de v0.31.8, sen esa tarxeta.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::settings::users::security_settings::SecuritySettings;
use crate::components::dashboard::settings::users::show_invitations::ShowInvitations;
use crate::components::dashboard::settings::users::show_users::ShowUsers;
use crate::components::proprietary::roles::manage_custom_roles::ManageCustomRoles;
use crate::utils::session;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    let s = session::session(cx).read(cx);
    if s.auth.is_some() && !s.permissions.can("member", "read") {
        return super::super::home::page(window, cx);
    }
    cx.new(Page::new).into()
}

struct Page {
    users: Entity<ShowUsers>,
    invitations: Entity<ShowInvitations>,
    custom_roles: Entity<ManageCustomRoles>,
    security: Entity<SecuritySettings>,
    _session: Subscription,
}

impl Page {
    fn new(cx: &mut Context<Self>) -> Self {
        let users = cx.new(ShowUsers::new);
        let weak = users.downgrade();
        let invitations = cx.new(|cx| {
            ShowInvitations::new(
                Rc::new(move |_, cx| {
                    weak.update(cx, |u, cx| u.refetch(cx)).ok();
                }),
                cx,
            )
        });
        let session = session::session(cx);
        Self {
            users,
            invitations,
            custom_roles: cx.new(ManageCustomRoles::new),
            security: cx.new(SecuritySettings::new),
            _session: cx.observe(&session, |_, _, cx| cx.notify()),
        }
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = session::session(cx).read(cx);
        let role = s.auth.as_ref().map(|a| a.role.clone()).unwrap_or_default();
        let is_owner = role == "owner";
        let is_owner_or_admin = is_owner || role == "admin";
        let can_create_members = s.permissions.can("member", "create");
        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .child(self.users.clone())
            .when(can_create_members, |el| el.child(self.invitations.clone()))
            .when(is_owner_or_admin, |el| el.child(self.custom_roles.clone()))
            .when(is_owner, |el| el.child(self.security.clone()))
    }
}
