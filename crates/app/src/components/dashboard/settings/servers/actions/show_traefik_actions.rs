//! ≈ `servers/actions/show-traefik-actions.tsx`: menú "Traefik" (reload, logs, env,
//! dashboard, portos, conflitos de certificados e versión).

use dokploy_api::routers::settings;
use gpui_kit::*;

use super::Menu;
use super::fix_certificate_conflicts::FixCertificateConflicts;
use crate::components::dashboard::settings::action_dialog::ActionDialog;
use crate::components::dashboard::settings::use_health_check_after_mutation::{self as health, Options};
use crate::components::dashboard::settings::web_server::{
    edit_traefik_env, manage_traefik_ports, show_modal_logs, update_traefik_version,
};
use crate::components::dashboard::shared::show_external_credentials::api_message;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::{dropdown_menu, sonner};
use crate::utils::api;

pub struct ShowTraefikActions {
    server_id: Option<String>,
    menu: Menu,
    /// `haveTraefikDashboardPortEnabled`
    dashboard_enabled: bool,
    /// `reloadTraefikIsLoading || isReloadHealthCheckExecuting`
    reloading: bool,
    /// `toggleDashboardIsLoading || isHealthCheckExecuting`
    toggling: bool,
    certificates: Entity<FixCertificateConflicts>,
    _sub: Subscription,
}

impl ShowTraefikActions {
    pub fn new(server_id: Option<String>, cx: &mut Context<Self>) -> Self {
        let certificates = cx.new(|cx| FixCertificateConflicts::new(server_id.clone(), cx));
        let sub = cx.observe(&certificates, |_, _, cx| cx.notify());
        let mut this = Self {
            server_id,
            menu: Menu::default(),
            dashboard_enabled: false,
            reloading: false,
            toggling: false,
            certificates,
            _sub: sub,
        };
        this.refetch_dashboard(cx);
        this
    }

    fn refetch_dashboard(&mut self, cx: &mut Context<Self>) {
        let server_id = self.server_id.clone();
        let request = api::call(cx, move |c| async move {
            settings::have_traefik_dashboard_port_enabled(&c, server_id.as_deref()).await
        });
        cx.spawn(async move |this, cx| {
            if let Ok(enabled) = request.await {
                this.update(cx, |this, cx| {
                    this.dashboard_enabled = enabled;
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.menu.close();
        self.reloading = true;
        cx.notify();
        let server_id = self.server_id.clone();
        let request = api::call(cx, move |c| async move { settings::reload_traefik(&c, server_id.as_deref()).await });
        cx.spawn(async move |this, cx| {
            let options = Options::new("Traefik Reloaded").poll_interval(4000);
            let result = health::execute(cx, request, options).await;
            this.update(cx, |this, cx| {
                this.reloading = false;
                if let Err(err) = result {
                    sonner::error(
                        api_message(&err).unwrap_or_else(|| "Failed to reload Traefik. Please try again.".into()),
                        cx,
                    );
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn confirm_dashboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu.close();
        cx.notify();
        let enabled = self.dashboard_enabled;
        let this = cx.entity().downgrade();
        ActionDialog::new(if enabled { "Disable Traefik Dashboard" } else { "Enable Traefik Dashboard" })
            .default_type()
            .disabled(self.toggling)
            .open(
                move || {
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(alert_block(
                            AlertType::Warning,
                            "The Traefik container will be recreated from scratch. This means the container will be deleted and created again, which may cause downtime in your applications.",
                        ))
                        .child(format!(
                            "Are you sure you want to {} the Traefik dashboard?",
                            if enabled { "disable" } else { "enable" }
                        ))
                        .into_any_element()
                },
                move |_, cx| {
                    this.update(cx, |this, cx| this.toggle_dashboard(!enabled, cx)).ok();
                },
                window,
                cx,
            );
    }

    fn toggle_dashboard(&mut self, enable: bool, cx: &mut Context<Self>) {
        self.toggling = true;
        cx.notify();
        let server_id = self.server_id.clone();
        let request = api::call(cx, move |c| async move {
            settings::toggle_dashboard(&c, enable, server_id.as_deref()).await
        });
        cx.spawn(async move |this, cx| {
            let options = Options::new("Traefik dashboard updated successfully").poll_interval(4000);
            let result = health::execute(cx, request, options).await;
            this.update(cx, |this, cx| {
                this.toggling = false;
                match result {
                    Ok(()) => this.refetch_dashboard(cx),
                    Err(err) => {
                        sonner::error(
                            api_message(&err).unwrap_or_else(|| {
                                "Failed to toggle dashboard. Please check if port 8080 is available.".into()
                            }),
                            cx,
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Elemento do menú que pecha o menú e abre un diálogo.
    fn dialog_item(
        &self,
        id: &'static str,
        label: &'static str,
        open: fn(Option<String>, &mut Window, &mut App),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        dropdown_menu::item(id)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.menu.close();
                cx.notify();
                open(this.server_id.clone(), window, cx);
            }))
            .child(label)
            .into_any_element()
    }
}

impl Render for ShowTraefikActions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut items = vec![
            dropdown_menu::item("traefik-reload")
                .on_click(cx.listener(|this, _, _, cx| {
                    if !this.reloading {
                        this.reload(cx);
                    }
                }))
                .child("Reload")
                .into_any_element(),
            self.dialog_item(
                "traefik-logs",
                "View Logs",
                |server_id, window, cx| show_modal_logs::open("dokploy-traefik", server_id, "standalone", window, cx),
                cx,
            ),
            self.dialog_item("traefik-env", "Modify Environment", edit_traefik_env::open, cx),
            dropdown_menu::item("traefik-dashboard")
                .on_click(cx.listener(|this, _, window, cx| this.confirm_dashboard(window, cx)))
                .child(if self.dashboard_enabled { "Disable Dashboard" } else { "Enable Dashboard" })
                .into_any_element(),
            self.dialog_item("traefik-ports", "Additional Port Mappings", manage_traefik_ports::open, cx),
        ];
        if self.certificates.read(cx).visible() {
            let certificates = self.certificates.clone();
            items.push(
                dropdown_menu::item("traefik-certificates")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.menu.close();
                        cx.notify();
                        certificates.update(cx, |c, cx| c.open(window, cx));
                    }))
                    .child("Fix Certificate Conflicts")
                    .into_any_element(),
            );
        }
        items.push(self.dialog_item("traefik-version", "Check Version", update_traefik_version::open, cx));

        let loading = self.reloading || self.toggling;
        self.menu.render("Traefik", loading, px(224.), items, |this: &mut Self| &mut this.menu, cx)
    }
}
