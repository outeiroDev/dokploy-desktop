//! ≈ `security/session-actions.tsx`: "Disconnect" e "Disconnect & ban" dunha sesión activa.
//! A mutation (`disconnectSession`) e o `refetch` viven en `ActivityTab::disconnect`.

use gpui_kit::*;

use super::activity_tab::ActivityTab;
use crate::components::dashboard::settings::servers::ui;
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Size, Variant};

/// Datos da sesión (`SessionActions` props).
#[derive(Clone)]
pub struct Session {
    pub terminal: String,
    pub user: String,
    pub from: Option<String>,
    pub is_panel_session: bool,
}

/// Os dous botóns (`flex justify-end gap-2`). `busy`: `disconnect.isPending`.
pub fn session_actions(ix: usize, session: Session, can_edit: bool, busy: bool, tab: WeakEntity<ActivityTab>) -> Div {
    let can_ban = session.from.as_deref().is_some_and(ui::is_ip) && !session.is_panel_session;
    let target = format!(
        "{} on {}{}",
        session.user,
        session.terminal,
        session.from.as_ref().map(|f| format!(" ({f})")).unwrap_or_default()
    );
    let disconnect_description = if session.is_panel_session {
        format!(
            "This session comes from the Dokploy panel, probably a teammate using the Dokploy terminal. Disconnect {target}?"
        )
    } else {
        format!("{target} will be disconnected immediately. They can log in again unless you also ban their IP.")
    };
    let ban_description = format!(
        "{target} will be disconnected and {} banned on every port until you unban it from the Fail2ban tab.",
        session.from.clone().unwrap_or_default()
    );
    let (terminal1, tab1) = (session.terminal.clone(), tab.clone());
    let (terminal2, ban_ip) = (session.terminal, session.from);
    div()
        .flex()
        .justify_end()
        .gap_2()
        .child(
            Button::new(("session-disconnect", ix))
                .variant(Variant::Outline)
                .size(Size::Sm)
                .disabled(!can_edit || busy)
                .on_click(move |_, window, cx| {
                    let (terminal, tab) = (terminal1.clone(), tab1.clone());
                    dialog_action::confirm(window, cx, "Disconnect session", disconnect_description.clone(), move |_, cx| {
                        tab.update(cx, |t, cx| t.disconnect(terminal.clone(), None, cx)).ok();
                    });
                })
                .child("Disconnect"),
        )
        .child(
            Button::new(("session-ban", ix))
                .variant(Variant::Destructive)
                .size(Size::Sm)
                .disabled(!can_edit || !can_ban || busy)
                .on_click(move |_, window, cx| {
                    let (terminal, ip, tab) = (terminal2.clone(), ban_ip.clone(), tab.clone());
                    dialog_action::confirm(window, cx, "Disconnect and ban IP", ban_description.clone(), move |_, cx| {
                        tab.update(cx, |t, cx| t.disconnect(terminal.clone(), ip.clone(), cx)).ok();
                    });
                })
                .child("Disconnect & ban"),
        )
}
