//! ≈ `components/dashboard/settings/users/show-users.tsx` (`ShowUsers`): os membros da
//! organización co rol, estado, 2FA e o menú de accións (Change Role, Add Permissions,
//! Delete User).

use std::rc::Rc;

use dokploy_api::routers::user;
use dokploy_api::schema::Member;
use dokploy_api::schema::overview::parse_date;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::project_assignments::remove_user_dialog;
use super::{add_permissions, change_role};
use crate::components::ui::dropdown_menu::{self as menu, Entry};
use crate::components::dashboard::settings::shell;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::table::{self, Column};
use crate::globals::color;
use crate::utils::api::{self, Remote};
use crate::utils::date::format_pppp;
use crate::utils::session;

/// `FREE_ROLES`
const FREE_ROLES: [&str; 3] = ["owner", "admin", "member"];

/// `RoleBadge` de `components/shared/user-picker.tsx`.
pub fn role_badge(role: &str) -> Div {
    badge(if role == "owner" { BadgeVariant::Default } else { BadgeVariant::Secondary }, role.to_string())
}

/// Que accións ten o usuario actual sobre un membro (a mesma lóxica que `ShowUsers`).
#[derive(Debug, PartialEq, Eq)]
pub struct MemberActions {
    pub edit_permissions: bool,
    pub change_role: bool,
    pub delete: bool,
    pub unlink: bool,
}

pub fn member_actions(
    member_role: &str,
    member_user_id: &str,
    current_user_id: &str,
    current_role: Option<&str>,
    can_delete_member: bool,
    is_cloud: bool,
) -> MemberActions {
    let is_self = member_user_id == current_user_id;
    let static_admin_or_owner = member_role == "owner" || member_role == "admin";
    let edit_permissions = !static_admin_or_owner && !is_self;
    let change_role = member_role != "owner"
        && !is_self
        && (current_role == Some("owner") || (current_role == Some("admin") && member_role != "admin"));
    let remove = member_role != "owner"
        && !is_self
        && (current_role == Some("owner")
            || (current_role == Some("admin") && member_role != "admin")
            || (can_delete_member && !static_admin_or_owner));
    MemberActions {
        edit_permissions,
        change_role,
        delete: remove && !is_cloud,
        unlink: remove && is_cloud,
    }
}

pub struct ShowUsers {
    members: Remote<Vec<Member>>,
    _session: Subscription,
}

impl ShowUsers {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let session = session::session(cx);
        let mut this = Self {
            members: Remote::Loading,
            _session: cx.observe(&session, |_, _, cx| cx.notify()),
        };
        this.refetch(cx);
        this
    }

    /// `utils.user.all.invalidate()`
    pub fn refetch(&mut self, cx: &mut Context<Self>) {
        let request = api::call(cx, |c| async move { user::all(&c).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.members = result.into();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ShowUsers {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = session::session(cx).read(cx);
        let current_user_id = s.auth.as_ref().map(|a| a.user.id.clone()).unwrap_or_default();
        let is_cloud = s.is_cloud;
        let can_delete_member = s.permissions.can("member", "delete");
        let licensed = s.have_valid_license;

        let body = match &self.members {
            Remote::Loading => shell::loading(px(240.)).into_any_element(),
            Remote::Failed(err) => alert_block(AlertType::Error, err.clone()).into_any_element(),
            Remote::Ready(members) if members.is_empty() => {
                shell::empty(Lucide::Users, "Invite users to your Dokploy account", px(240.)).into_any_element()
            }
            Remote::Ready(members) => {
                let custom = members.iter().filter(|m| !FREE_ROLES.contains(&m.role.as_str())).count();
                let current_role = members.iter().find(|m| m.user.id == current_user_id).map(|m| m.role.clone());
                let columns = [
                    Column::flex(2.),
                    Column::flex(1.),
                    Column::flex(1.),
                    Column::flex(1.),
                    Column::flex(1.6),
                    Column::fixed(80.).right(),
                ];
                let center = |el: AnyElement| div().w_full().flex().justify_center().child(el).into_any_element();
                let header = table::column_header(
                    &columns,
                    vec![
                        "Email".into_any_element(),
                        center("Role".into_any_element()),
                        center("Status".into_any_element()),
                        center("2FA".into_any_element()),
                        center("Created At".into_any_element()),
                        "Actions".into_any_element(),
                    ],
                );
                let weak = cx.entity().downgrade();
                let on_done: change_role::OnDone = Rc::new(move |_, cx| {
                    weak.update(cx, |this, cx| this.refetch(cx)).ok();
                });
                let count = members.len();
                let rows = members.iter().enumerate().map(|(i, member)| {
                    let actions = member_actions(
                        &member.role,
                        &member.user.id,
                        &current_user_id,
                        current_role.as_deref(),
                        can_delete_member,
                        is_cloud,
                    );
                    let email = div()
                        .flex()
                        .min_w_0()
                        .child(div().truncate().child(member.user.email.clone()))
                        .when(member.user.id == current_user_id, |el| {
                            el.child(div().ml_1().text_color(color::muted_foreground()).child("(You)"))
                        });
                    let banned = member.user.banned.unwrap_or(false);
                    let status = badge(
                        if banned { BadgeVariant::Destructive } else { BadgeVariant::Outline },
                        if banned { "Deactivated" } else { "Active" },
                    );
                    let two_factor = if member.user.two_factor_enabled.unwrap_or(false) { "Enabled" } else { "Disabled" };
                    let created = member
                        .created_at
                        .as_deref()
                        .and_then(parse_date)
                        .map(format_pppp)
                        .unwrap_or_default();
                    let trigger_id = SharedString::from(format!("user-actions-{}", member.id));
                    // Unlink (cloud) vai por better-auth: non se ofrece (ver remove_user_dialog).
                    let has_any = actions.edit_permissions || actions.change_role || actions.delete;
                    let menu = if has_any {
                        let (member_id, role, email_text, user_id) =
                            (member.id.clone(), member.role.clone(), member.user.email.clone(), member.user.id.clone());
                        let on_done = on_done.clone();
                        menu::dropdown(
                            trigger_id.clone(),
                            Button::new(trigger_id)
                                .variant(Variant::Ghost)
                                .size(Size::IconSm)
                                .size_8()
                                .child(icon(Lucide::Ellipsis)),
                            true,
                            None,
                            move |_, _, _| {
                                let mut entries = vec![Entry::Label("Actions".into())];
                                if actions.change_role {
                                    let (id, role, email, done) =
                                        (member_id.clone(), role.clone(), email_text.clone(), on_done.clone());
                                    entries.push(Entry::item(None::<Div>, "Change Role", move |window, cx| {
                                        change_role::open(id.clone(), role.clone(), email.clone(), done.clone(), window, cx)
                                    }));
                                }
                                if actions.edit_permissions {
                                    let (id, role) = (user_id.clone(), role.clone());
                                    entries.push(Entry::item(None::<Div>, "Add Permissions", move |window, cx| {
                                        add_permissions::open(id.clone(), role.clone(), window, cx)
                                    }));
                                }
                                if actions.delete {
                                    let (id, email, done) = (user_id.clone(), email_text.clone(), on_done.clone());
                                    entries.push(
                                        Entry::item(None::<Div>, "Delete User", move |window, cx| {
                                            remove_user_dialog::open(id.clone(), email.clone(), done.clone(), window, cx)
                                        })
                                        .color(color::red_500()),
                                    );
                                }
                                entries
                            },
                        )
                        .into_any_element()
                    } else {
                        Button::new(trigger_id)
                            .variant(Variant::Ghost)
                            .size(Size::IconSm)
                            .size_8()
                            .disabled(true)
                            .child(icon(Lucide::Ellipsis).text_color(color::muted_foreground()))
                            .into_any_element()
                    };
                    table::column_row(
                        ("user-row", i),
                        &columns,
                        vec![
                            email.into_any_element(),
                            center(role_badge(&member.role).into_any_element()),
                            center(status.into_any_element()),
                            center(two_factor.into_any_element()),
                            center(
                                div()
                                    .text_sm()
                                    .text_color(color::muted_foreground())
                                    .child(created)
                                    .into_any_element(),
                            ),
                            menu,
                        ],
                        i + 1 == count,
                    )
                });
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .min_h(px(240.))
                    .when(!licensed && custom > 0, |el| {
                        let users = if custom == 1 { "1 user".to_string() } else { format!("{custom} users") };
                        el.child(alert_block(
                            AlertType::Warning,
                            format!(
                                "You have {users} assigned to custom roles. Custom roles will not work without a valid Enterprise license. Please activate your license or change these users to a free role (Admin or Member)."
                            ),
                        ))
                    })
                    .child(div().flex().flex_col().w_full().child(header).children(rows))
                    .into_any_element()
            }
        };

        shell::settings_card(
            shell::max_w_5xl(),
            div()
                .flex()
                .flex_col()
                .child(shell::header(Lucide::Users, "Users", "Add your users to your Dokploy account."))
                .child(shell::content().child(body)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::member_actions;

    #[test]
    fn owner_can_manage_members_but_not_itself() {
        let a = member_actions("member", "u2", "u1", Some("owner"), false, false);
        assert!(a.change_role && a.edit_permissions && a.delete && !a.unlink);
        let me = member_actions("owner", "u1", "u1", Some("owner"), true, false);
        assert!(!me.change_role && !me.edit_permissions && !me.delete);
    }

    #[test]
    fn admin_cannot_touch_other_admins() {
        let a = member_actions("admin", "u2", "u1", Some("admin"), true, true);
        assert!(!a.change_role && !a.edit_permissions && !a.delete && !a.unlink);
        let m = member_actions("developer", "u3", "u1", Some("admin"), false, true);
        assert!(m.change_role && m.edit_permissions && m.unlink && !m.delete);
    }
}
