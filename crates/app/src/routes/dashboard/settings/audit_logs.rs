//! `/dashboard/settings/audit-logs` · `apps/dokploy/src/routes/dashboard/settings/audit-logs.tsx`
//!
//! `beforeLoad`: sen `auditLog.read` volve ao perfil (se falla a query, quédase).

use dokploy_api::routers::user;
use gpui_kit::*;

use crate::components::proprietary::audit_logs::show_audit_logs::ShowAuditLogs;
use crate::router::{self, Route, Settings};
use crate::utils::api;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| AuditLogsPage::new(window, cx)).into()
}

struct AuditLogsPage {
    audit_logs: Entity<ShowAuditLogs>,
    _before_load: Task<()>,
}

impl AuditLogsPage {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let permissions = api::call(cx, |c| async move { user::get_permissions(&c).await });
        let before_load = cx.spawn_in(window, async move |this, cx| {
            if let Ok(p) = permissions.await
                && !p.can("auditLog", "read")
            {
                this.update_in(cx, |_, window, cx| router::navigate(Route::Settings(Settings::Profile), window, cx))
                    .ok();
            }
        });
        Self {
            audit_logs: cx.new(ShowAuditLogs::new),
            _before_load: before_load,
        }
    }
}

impl Render for AuditLogsPage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().gap_4().w_full().child(self.audit_logs.clone())
    }
}
