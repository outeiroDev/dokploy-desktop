//! `/dashboard/project/$projectId/environment/$environmentId/services/compose/$composeId`
//! · `apps/dokploy/src/routes/dashboard/project/$projectId/environment/$environmentId/services/compose/$composeId.tsx`

use gpui_kit::*;

use crate::components::shared::service_tabs::{ServiceTab, ServiceTabs};
use crate::router::Route;

/// Mesmas pestanas (e orde) que o `<Tabs>` da páxina en Dokploy.
const TABS: &[ServiceTab] = &[
    ServiceTab { value: "general", title: "General", port_from: &["dashboard/compose/general"] },
    ServiceTab { value: "environment", title: "Environment", port_from: &["dashboard/application/environment"] },
    ServiceTab { value: "domains", title: "Domains", port_from: &["dashboard/application/domains"] },
    ServiceTab { value: "deployments", title: "Deployments", port_from: &["dashboard/application/deployments"] },
    ServiceTab { value: "containers", title: "Containers", port_from: &["dashboard/compose/containers"] },
    ServiceTab { value: "backups", title: "Backups", port_from: &["dashboard/database/backups"] },
    ServiceTab { value: "schedules", title: "Schedules", port_from: &["dashboard/application/schedules"] },
    ServiceTab { value: "volumeBackups", title: "Volume Backups", port_from: &["dashboard/application/volume-backups"] },
    ServiceTab { value: "logs", title: "Logs", port_from: &["dashboard/compose/logs"] },
    ServiceTab { value: "patches", title: "Patches", port_from: &["dashboard/application/patches"] },
    ServiceTab { value: "monitoring", title: "Monitoring", port_from: &["dashboard/monitoring/free/container", "dashboard/monitoring/paid/container"] },
    ServiceTab { value: "advanced", title: "Advanced", port_from: &["dashboard/compose/advanced"] },
];

/// Pestanas xa portadas (provisional ata que se porte a páxina do servizo).
fn content(route: &Route, value: &str, window: &mut Window, cx: &mut App) -> Option<AnyView> {
    use crate::components::dashboard::application::{advanced, patches};
    match value {
        "advanced" => Some(advanced::tab(route, window, cx)),
        "patches" => Some(patches::tab(route, window, cx)),
        _ => None,
    }
}

pub fn page(route: Route, _: &mut Window, cx: &mut App) -> AnyView {
    ServiceTabs::view_with(route, TABS, Some(content), cx)
}
