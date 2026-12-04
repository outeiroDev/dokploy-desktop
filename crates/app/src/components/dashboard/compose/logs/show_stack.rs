//! ≈ `components/dashboard/compose/logs/show-stack.tsx` (`ShowDockerLogsStack`): a mesma
//! tarxeta que `show.rs` co interruptor Native (`getContainersByAppNameMatch`) /
//! Swarm (`getStackContainersByAppName`).

use gpui_kit::*;

use super::show::ShowDockerLogsCompose;

/// `<ShowDockerLogsStack serverId appName serviceId />`
pub fn view(
    app_name: String,
    server_id: Option<String>,
    service_id: Option<String>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<ShowDockerLogsCompose> {
    cx.new(|cx| ShowDockerLogsCompose::new(app_name, "stack", server_id, service_id, window, cx))
}
