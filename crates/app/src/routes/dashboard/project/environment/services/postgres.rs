//! `/dashboard/project/$projectId/environment/$environmentId/services/postgres/$postgresId`
//! · `apps/dokploy/src/routes/dashboard/project/$projectId/environment/$environmentId/services/postgres/$postgresId.tsx`

use gpui_kit::*;

use crate::components::shared::service_tabs::{ServiceTab, ServiceTabs};
use crate::router::Route;

/// Mesmas pestanas (e orde) que o `<Tabs>` da páxina en Dokploy.
const TABS: &[ServiceTab] = &[
    ServiceTab { value: "general", title: "General", port_from: &["dashboard/postgres/general"] },
    ServiceTab { value: "environment", title: "Environment", port_from: &["dashboard/application/environment"] },
    ServiceTab { value: "logs", title: "Logs", port_from: &["dashboard/application/logs"] },
    ServiceTab { value: "monitoring", title: "Monitoring", port_from: &["dashboard/monitoring/free/container", "dashboard/monitoring/paid/container"] },
    ServiceTab { value: "backups", title: "Backups", port_from: &["dashboard/database/backups"] },
    ServiceTab { value: "advanced", title: "Advanced", port_from: &["dashboard/shared"] },
];

pub fn page(route: Route, _: &mut Window, cx: &mut App) -> AnyView {
    ServiceTabs::view(route, TABS, cx)
}
