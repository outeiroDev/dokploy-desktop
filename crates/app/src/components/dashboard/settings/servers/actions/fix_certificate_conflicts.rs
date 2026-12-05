//! ≈ `servers/actions/fix-certificate-conflicts.tsx`: elemento "Fix Certificate Conflicts"
//! do menú Traefik (só se hai hosts afectados) e o aviso tras cambiar un dominio.

use dokploy_api::routers::settings;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::settings::action_dialog::ActionDialog;
use crate::components::dashboard::settings::use_health_check_after_mutation::{self as health, Options};
use crate::components::dashboard::shared::show_external_credentials::api_message;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::sonner;
use crate::utils::api;

const INLINE_LIMIT: usize = 3;

fn describe_hosts(hosts: &[String]) -> String {
    if hosts.len() <= INLINE_LIMIT { hosts.join(", ") } else { format!("{} hosts", hosts.len()) }
}

/// `showCertificateConflictsHint(hosts)` (`toast.warning`, 10 s).
pub fn show_certificate_conflicts_hint(hosts: &[String], window: &mut Window, cx: &mut App) {
    if hosts.is_empty() {
        return;
    }
    window.push_notification(
        Notification::warning("Use Fix Certificate Conflicts in this server's Traefik actions to remove it.").title(
            format!("An old Let's Encrypt certificate is still served for {}", describe_hosts(hosts)),
        ),
        cx,
    );
}

/// Estado de `<FixCertificateConflicts serverId>`; o menú pinta o elemento se `visible()`.
pub struct FixCertificateConflicts {
    server_id: Option<String>,
    /// `settings.certificateConflicts`
    hosts: Vec<String>,
    pub pending: bool,
}

impl FixCertificateConflicts {
    pub fn new(server_id: Option<String>, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            server_id,
            hosts: Vec::new(),
            pending: false,
        };
        this.refetch(cx);
        this
    }

    /// `if (!hosts?.length) return null`
    pub fn visible(&self) -> bool {
        !self.hosts.is_empty()
    }

    /// `utils.settings.certificateConflicts.invalidate()`
    fn refetch(&mut self, cx: &mut Context<Self>) {
        let server_id = self.server_id.clone();
        let request = api::call(cx, move |c| async move {
            settings::certificate_conflicts(&c, server_id.as_deref()).await
        });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.hosts = result.unwrap_or_default();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let hosts = self.hosts.clone();
        let this = cx.entity().downgrade();
        ActionDialog::new("Fix Certificate Conflicts").default_type().disabled(self.pending).open(
            move || {
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(alert_block(
                        AlertType::Warning,
                        "Traefik will restart. Sites on this server will be down until it is back up.",
                    ))
                    .child(if hosts.len() > INLINE_LIMIT {
                        format!(
                            "An old Let's Encrypt certificate is served instead of the one you chose. It will be removed for {} hosts.",
                            hosts.len()
                        )
                    } else {
                        "An old Let's Encrypt certificate is served instead of the one you chose. It will be removed for:"
                            .to_string()
                    })
                    // `ViewAllDialog` cando son máis de 3: aquí a lista vai no propio diálogo.
                    .child(
                        div()
                            .id("certificate-conflict-hosts")
                            .flex()
                            .flex_col()
                            .max_h(px(200.))
                            .overflow_y_scroll()
                            .font_family("monospace")
                            .text_sm()
                            .when(hosts.len() > INLINE_LIMIT, |el| el.child(div().font_weight(FontWeight::MEDIUM).child("Hosts to fix")))
                            .children(hosts.iter().map(|h| div().child(h.clone()))),
                    )
                    .into_any_element()
            },
            move |_, cx| {
                this.update(cx, |this, cx| this.fix(cx)).ok();
            },
            window,
            cx,
        );
    }

    fn fix(&mut self, cx: &mut Context<Self>) {
        self.pending = true;
        cx.notify();
        let (server_id, hosts) = (self.server_id.clone(), self.hosts.clone());
        let request = api::call(cx, move |c| async move {
            settings::fix_certificate_conflicts(&c, &hosts, server_id.as_deref()).await
        });
        cx.spawn(async move |this, cx| {
            let removed = match request.await {
                Ok(removed) => removed,
                Err(err) => {
                    let message = api_message(&err).unwrap_or_else(|| "Failed to fix certificate conflicts".into());
                    this.update(cx, |this, cx| {
                        this.pending = false;
                        sonner::error(message, cx);
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            };
            if removed.is_empty() {
                this.update(cx, |this, cx| {
                    this.pending = false;
                    sonner::success("No certificate conflicts found", None, cx);
                    this.refetch(cx);
                })
                .ok();
                return;
            }
            let options = Options::new("Certificate conflicts fixed").poll_interval(4000);
            let _ = health::execute(cx, async { Ok(()) }, options).await;
            this.update(cx, |this, cx| {
                this.pending = false;
                this.refetch(cx);
            })
            .ok();
        })
        .detach();
    }
}
