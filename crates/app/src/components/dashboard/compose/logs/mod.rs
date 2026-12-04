//! ≈ `components/dashboard/compose/logs`: pestana "Logs" do compose.

pub mod show;
pub mod show_stack;

use gpui_kit::*;

use crate::components::dashboard::compose::compose_query::{self, ComposeQuery};
use crate::router::Route;

/// Monta a pestana para o servizo da ruta (`Route::Service { kind, service_id, .. }`):
/// `ShowDockerLogsCompose` se `composeType === "docker-compose"`; se non, `ShowDockerLogsStack`.
pub fn tab(route: &Route, _: &mut Window, cx: &mut App) -> AnyView {
    let Route::Service { service_id, .. } = route else {
        unreachable!("pestana de servizo")
    };
    let query = compose_query::get(service_id, cx);
    cx.new(|cx| LogsTab {
        _sub: cx.observe(&query, |_, _, cx| cx.notify()),
        query,
        view: None,
    })
    .into()
}

struct LogsTab {
    query: Entity<ComposeQuery>,
    view: Option<AnyView>,
    _sub: Subscription,
}

impl Render for LogsTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.view.is_none()
            && let Some(data) = self.query.read(cx).data().cloned()
        {
            let server_id = data.server_id.clone();
            let service_id = Some(data.compose_id.clone());
            self.view = Some(if data.compose_type() == "docker-compose" {
                cx.new(|cx| show::ShowDockerLogsCompose::new(data.app_name, "docker-compose", server_id, service_id, window, cx))
                    .into()
            } else {
                show_stack::view(data.app_name, server_id, service_id, window, cx).into()
            });
        }
        div().children(self.view.clone())
    }
}
