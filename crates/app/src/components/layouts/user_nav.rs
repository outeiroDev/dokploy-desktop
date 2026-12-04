//! ≈ `components/layouts/user-nav.tsx`: botón da conta no pé do menú.
//! Pendente: o `DropdownMenu` (Profile, Home, modo, Log out...).

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::avatar;
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};
use crate::utils::session::Session;

/// `SidebarMenuButton size="lg"` co avatar, "Account" e o email.
pub fn button(collapsed: bool, session: &Session) -> impl IntoElement {
    let user = session.auth.as_ref().map(|a| &a.user);
    let full_name = user
        .map(|u| {
            format!(
                "{} {}",
                u.first_name.as_deref().unwrap_or(""),
                u.last_name.as_deref().unwrap_or("")
            )
            .trim()
            .to_string()
        })
        .unwrap_or_default();
    let email = user.map(|u| u.email.clone()).unwrap_or_default();

    div()
        .id("user-nav")
        .flex()
        .items_center()
        .gap_2()
        .rounded(radius::md())
        .cursor_pointer()
        .hover(|s| s.bg(color::sidebar_accent()))
        .when(collapsed, |el| el.size_8())
        .when(!collapsed, |el| el.w_full().h_12().p_2())
        .child(avatar::fallback(avatar::initials(&full_name), px(32.), radius::lg()))
        .when(!collapsed, |el| {
            el.child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .line_height(rems(1.25))
                    .child(div().truncate().font_weight(FontWeight::SEMIBOLD).child("Account"))
                    .child(div().truncate().text_xs().child(email)),
            )
            .child(div().ml_auto().child(icon(Lucide::ChevronsUpDown)))
        })
}
