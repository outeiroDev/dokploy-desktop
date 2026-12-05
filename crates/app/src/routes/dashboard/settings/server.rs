//! `/dashboard/settings/server` · `apps/dokploy/src/routes/dashboard/settings/server.tsx`
//!
//! `beforeLoad`: en Dokploy Cloud redirixe a Home e un `member` vai a Profile.

use gpui_kit::*;

use crate::components::dashboard::database::backups::show_backups::ShowBackups;
use crate::components::dashboard::settings::web_domain::WebDomain;
use crate::components::dashboard::settings::web_server::WebServer;
use crate::components::ui::card;
use crate::globals::radius;
use crate::utils::session;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    let (is_cloud, member) = {
        let s = session::session(cx).read(cx);
        (s.is_cloud, s.auth.as_ref().is_some_and(|m| m.role == "member"))
    };
    if is_cloud {
        return super::super::home::page(window, cx);
    }
    if member {
        return super::profile::page(window, cx);
    }
    cx.new(|cx| Page::new(window, cx)).into()
}

struct Page {
    web_domain: Entity<WebDomain>,
    web_server: Entity<WebServer>,
    /// `<ShowBackups id={user.userId} databaseType="web-server" />`: créase ao ter o usuario.
    backups: Option<Entity<ShowBackups>>,
    _session: Subscription,
}

impl Page {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let session = session::session(cx);
        let sub = cx.observe(&session, |this, _, cx| this.ensure_backups(cx));
        let mut this = Self {
            web_domain: cx.new(|cx| WebDomain::new(window, cx)),
            web_server: cx.new(WebServer::new),
            backups: None,
            _session: sub,
        };
        this.ensure_backups(cx);
        this
    }

    fn ensure_backups(&mut self, cx: &mut Context<Self>) {
        if self.backups.is_some() {
            return;
        }
        let user_id = session::session(cx).read(cx).auth.as_ref().map(|m| m.user.id.clone());
        if let Some(id) = user_id {
            self.backups = Some(cx.new(|cx| ShowBackups::web_server(&id, cx)));
            cx.notify();
        }
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // `<div className="h-full rounded-xl max-w-5xl mx-auto flex flex-col gap-4">`
        div().w_full().child(
            div()
                .flex()
                .flex_col()
                .gap_4()
                .w_full()
                .max_w(px(1024.))
                .mx_auto()
                .child(self.web_domain.clone())
                .child(self.web_server.clone())
                .children(self.backups.clone().map(|backups| {
                    // `<Card className="h-full bg-sidebar p-1.5 sm:p-2.5 rounded-xl mx-auto w-full">`
                    card::sidebar_card().p_2p5().rounded(radius::xl()).child(backups)
                })),
        )
    }
}
