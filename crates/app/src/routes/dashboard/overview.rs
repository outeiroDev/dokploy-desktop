//! `/dashboard/overview` · `apps/dokploy/src/routes/dashboard/overview.tsx`
//!
//! Pestanas Services / Backups / Domains / Deployments segundo os permisos
//! (`?tab=` e `?subtab=` iniciais). Cada pestana móntase a primeira vez que se abre.

use gpui_kit::*;

use crate::components::dashboard::overview::show_overview_backups::ShowOverviewBackups;
use crate::components::dashboard::overview::show_overview_deployments::ShowOverviewDeployments;
use crate::components::dashboard::overview::show_overview_domains::ShowOverviewDomains;
use crate::components::dashboard::overview::show_overview_services::ShowOverviewServices;
use crate::components::ui::tabs;
use crate::utils::session;

pub fn page(tab: Option<String>, subtab: Option<String>, window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| Overview::new(tab, subtab, window, cx)).into()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Services,
    Backups,
    Domains,
    Deployments,
}

impl Tab {
    /// `DEFAULT_TAB = "services"`
    fn parse(value: Option<&str>) -> Self {
        match value {
            Some("backups") => Self::Backups,
            Some("domains") => Self::Domains,
            Some("deployments") => Self::Deployments,
            _ => Self::Services,
        }
    }
}

pub struct Overview {
    tab: Tab,
    subtab: Option<String>,
    services: Option<Entity<ShowOverviewServices>>,
    backups: Option<Entity<ShowOverviewBackups>>,
    domains: Option<Entity<ShowOverviewDomains>>,
    deployments: Option<Entity<ShowOverviewDeployments>>,
    _session: Subscription,
}

impl Overview {
    fn new(tab: Option<String>, subtab: Option<String>, _: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            tab: Tab::parse(tab.as_deref()),
            subtab,
            services: None,
            backups: None,
            domains: None,
            deployments: None,
            _session: cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
        }
    }

    fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        cx.notify();
    }

    fn content(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) -> AnyView {
        match tab {
            Tab::Services => self
                .services
                .get_or_insert_with(|| cx.new(|cx| ShowOverviewServices::new(window, cx)))
                .clone()
                .into(),
            Tab::Backups => self
                .backups
                .get_or_insert_with(|| cx.new(ShowOverviewBackups::new))
                .clone()
                .into(),
            Tab::Domains => self
                .domains
                .get_or_insert_with(|| cx.new(ShowOverviewDomains::new))
                .clone()
                .into(),
            Tab::Deployments => {
                let subtab = self.subtab.take();
                self.deployments
                    .get_or_insert_with(|| cx.new(|cx| ShowOverviewDeployments::new(subtab.as_deref(), window, cx)))
                    .clone()
                    .into()
            }
        }
    }
}

impl Render for Overview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let permissions = session::session(cx).read(cx).permissions.clone();
        let can_see_backups = permissions.can("backup", "read") && permissions.can("volumeBackup", "read");
        let can_see_domains = permissions.can("domain", "read");
        let can_see_deployments = permissions.can("deployment", "read");

        // Unha pestana sen permiso cae á de por defecto.
        let active = match self.tab {
            Tab::Backups if !can_see_backups => Tab::Services,
            Tab::Domains if !can_see_domains => Tab::Services,
            Tab::Deployments if !can_see_deployments => Tab::Services,
            tab => tab,
        };

        let mut list = tabs::list().child(tabs::trigger(
            "tab-services",
            "Services",
            active == Tab::Services,
            cx.listener(|this, _, _, cx| this.set_tab(Tab::Services, cx)),
        ));
        for (enabled, tab, id, label) in [
            (can_see_backups, Tab::Backups, "tab-backups", "Backups"),
            (can_see_domains, Tab::Domains, "tab-domains", "Domains"),
            (can_see_deployments, Tab::Deployments, "tab-deployments", "Deployments"),
        ] {
            if enabled {
                list = list.child(tabs::trigger(
                    id,
                    label,
                    active == tab,
                    cx.listener(move |this, _, _, cx| this.set_tab(tab, cx)),
                ));
            }
        }

        // `Tabs`: `flex flex-col gap-2`; `TabsContent`: `mt-2 flex-1 text-sm`.
        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(div().flex().child(list))
            .child(div().mt_2().flex_1().text_sm().child(self.content(active, window, cx)))
    }
}
