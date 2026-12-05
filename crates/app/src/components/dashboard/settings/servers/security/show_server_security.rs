//! ≈ `security/show-server-security.tsx`: o diálogo "Server Security" coas cinco pestanas.

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use super::activity_tab::ActivityTab;
use super::exposed_ports_tab::ExposedPortsTab;
use super::fail2ban_tab::Fail2banTab;
use super::ssh_tab::SshTab;
use super::updates_tab::UpdatesTab;
use crate::components::dashboard::settings::servers::ui;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::tabs;
use crate::utils::session;

pub fn open(server_id: String, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| ShowServerSecurity::new(server_id, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w(px(1024.))
            .title(ui::dialog_header(
                div().flex().items_center().gap_2().child(icon(Lucide::ShieldCheck).size_5()).child("Server Security"),
                Some(
                    "Harden this server and review what is exposed and who is connecting to it. Changes are applied directly on the server over SSH.",
                ),
            ))
            .child(
                div()
                    .id("server-security-scroll")
                    .max_h(window.viewport_size().height * 0.75)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Fail2ban,
    Ports,
    Ssh,
    Updates,
    Activity,
}

pub struct ShowServerSecurity {
    server_id: String,
    tab: Tab,
    fail2ban: Option<Entity<Fail2banTab>>,
    ports: Option<Entity<ExposedPortsTab>>,
    ssh: Option<Entity<SshTab>>,
    updates: Option<Entity<UpdatesTab>>,
    activity: Option<Entity<ActivityTab>>,
}

impl ShowServerSecurity {
    fn new(server_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            server_id,
            tab: Tab::Fail2ban,
            fail2ban: None,
            ports: None,
            ssh: None,
            updates: None,
            activity: None,
        };
        this.select(Tab::Fail2ban, window, cx);
        this
    }

    /// `canEdit = !!permissions?.server.create`
    fn can_edit(cx: &App) -> bool {
        session::session(cx).read(cx).permissions.can("server", "create")
    }

    fn select(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        self.tab = tab;
        let id = self.server_id.clone();
        let can_edit = Self::can_edit(cx);
        match tab {
            Tab::Fail2ban if self.fail2ban.is_none() => {
                self.fail2ban = Some(cx.new(|cx| Fail2banTab::new(id, can_edit, window, cx)));
            }
            Tab::Ports if self.ports.is_none() => self.ports = Some(cx.new(|cx| ExposedPortsTab::new(id, cx))),
            Tab::Ssh if self.ssh.is_none() => self.ssh = Some(cx.new(|cx| SshTab::new(id, can_edit, window, cx))),
            Tab::Updates if self.updates.is_none() => self.updates = Some(cx.new(|cx| UpdatesTab::new(id, cx))),
            Tab::Activity if self.activity.is_none() => {
                self.activity = Some(cx.new(|cx| ActivityTab::new(id, can_edit, window, cx)))
            }
            _ => {}
        }
        cx.notify();
    }
}

impl Render for ShowServerSecurity {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let triggers = [
            (Tab::Fail2ban, "Fail2ban"),
            (Tab::Ports, "Exposed Ports"),
            (Tab::Ssh, "SSH"),
            (Tab::Updates, "Updates"),
            (Tab::Activity, "Activity"),
        ];
        let list = tabs::list().w_full().children(triggers.into_iter().map(|(tab, label)| {
            tabs::trigger(
                SharedString::from(format!("security-tab-{label}")),
                label,
                self.tab == tab,
                cx.listener(move |this, _, window, cx| this.select(tab, window, cx)),
            )
        }));
        let content: Option<AnyView> = match self.tab {
            Tab::Fail2ban => self.fail2ban.clone().map(Into::into),
            Tab::Ports => self.ports.clone().map(Into::into),
            Tab::Ssh => self.ssh.clone().map(Into::into),
            Tab::Updates => self.updates.clone().map(Into::into),
            Tab::Activity => self.activity.clone().map(Into::into),
        };
        div().flex().flex_col().gap_2().w_full().child(list).children(content)
    }
}
