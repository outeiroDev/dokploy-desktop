//! ≈ `paid/container/show-paid-compose-monitoring.tsx` (`ComposePaidMonitoring`): o mesmo
//! selector de contedores que a versión gratuíta, coa monitorización de pago debaixo.

use std::rc::Rc;

use gpui_kit::*;

use super::show_paid_container_monitoring::ContainerPaidMonitoring;
use crate::components::dashboard::monitoring::free::container::show_free_compose_monitoring::{
    ComposeMonitoring, Content,
};

/// `<ComposePaidMonitoring serverId baseUrl appName token appType />`
pub fn compose_paid_monitoring(
    app_name: String,
    app_type: &'static str,
    server_id: Option<String>,
    base_url: String,
    token: String,
    window: &mut Window,
    cx: &mut App,
) -> Entity<ComposeMonitoring> {
    let build: Content = Rc::new(move |container_app_name, _, cx| {
        let (base_url, token) = (base_url.clone(), token.clone());
        cx.new(|cx| ContainerPaidMonitoring::new(container_app_name, base_url, token, cx)).into()
    });
    cx.new(|cx| ComposeMonitoring::new(app_name, app_type, server_id, build, window, cx))
}
