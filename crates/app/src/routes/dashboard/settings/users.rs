//! `/dashboard/settings/users` · `apps/dokploy/src/routes/dashboard/settings/users.tsx`
//!
//! Sen `member.read` redirixe a Home (`beforeLoad`). Pendentes: `ShowProjectAssignments`
//! (`components/dashboard/settings/users/project-assignments`) e `ManageCustomRoles`
//! (`components/proprietary/roles`): no seu sitio hai un aviso con "Abrir na web".

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::settings::shell;
use crate::components::dashboard::settings::users::security_settings::SecuritySettings;
use crate::components::dashboard::settings::users::show_invitations::ShowInvitations;
use crate::components::dashboard::settings::users::show_users::ShowUsers;
use crate::components::shared::placeholder::pending_from;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::utils::{api, session};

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
            security: cx.new(SecuritySettings::new),
            _session: cx.observe(&session, |_, _, cx| cx.notify()),
        }
    }
}

/// Sección aínda sen portar: de onde sae e o botón para abrila na web.
fn pending_card(id: &'static str, glyph: Lucide, title: &'static str, port_from: &'static [&'static str], cx: &App) -> Div {
    let url = format!("{}/dashboard/settings/users", api::base_url(cx));
    shell::settings_card(
        shell::max_w_5xl(),
        div().flex().flex_col().child(shell::header(glyph, title, "Pendente de portar")).child(
            shell::content()
                .gap_4()
                .child(pending_from(port_from, cx))
                .child(
                    div().child(
                        Button::new(id)
                            .variant(Variant::Outline)
                            .on_click(move |_, _, cx| cx.open_url(&url))
                            .child(icon(Lucide::ExternalLink))
                            .child("Abrir na web"),
                    ),
                ),
        ),
    )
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
            .when(is_owner_or_admin, |el| {
                el.child(pending_card(
                    "open-project-assignments",
                    Lucide::Folder,
                    "Project Assignments",
                    &["dashboard/settings/users/project-assignments"],
                    cx,
                ))
                .child(pending_card(
                    "open-custom-roles",
                    Lucide::ShieldCheck,
                    "Custom Roles",
                    &["proprietary/roles"],
                    cx,
                ))
            })
            .when(is_owner, |el| el.child(self.security.clone()))
    }
}
