//! ≈ `components/dashboard/compose/containers`: pestana "Containers" do compose.

pub mod show_compose_containers;

use gpui_kit::*;

use crate::components::dashboard::compose::compose_query::{self, ComposeQuery};
use crate::router::Route;
use crate::utils::api;
use show_compose_containers::ShowComposeContainers;

/// Monta a pestana para o servizo da ruta (`Route::Service { kind, service_id, .. }`):
/// `<ShowComposeContainers serverId appName appType serviceId />` cos datos de `compose.one`.
pub fn tab(route: &Route, _: &mut Window, cx: &mut App) -> AnyView {
    let Route::Service { service_id, .. } = route else {
        unreachable!("pestana de servizo")
    };
    let web_url = format!("{}{}", api::base_url(cx), route.path());
    let query = compose_query::get(service_id, cx);
    cx.new(|cx| {
        let mut this = ContainersTab {
            _sub: cx.observe(&query, |this: &mut ContainersTab, _, cx| this.sync(cx)),
            query,
            web_url,
            view: None,
        };
        this.sync(cx);
        this
    })
    .into()
}

struct ContainersTab {
    query: Entity<ComposeQuery>,
    web_url: String,
    view: Option<Entity<ShowComposeContainers>>,
    _sub: Subscription,
}

impl ContainersTab {
    /// Crea a táboa cando chega `compose.one`.
    fn sync(&mut self, cx: &mut Context<Self>) {
        if self.view.is_some() {
            return;
        }
        let Some(data) = self.query.read(cx).data().cloned() else { return };
        let app_type = if data.compose_type() == "stack" { "stack" } else { "docker-compose" };
        let web_url = self.web_url.clone();
        self.view = Some(cx.new(|cx| {
            ShowComposeContainers::new(data.app_name, app_type, data.server_id, Some(data.compose_id), web_url, cx)
        }));
        cx.notify();
    }
}

impl Render for ContainersTab {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().children(self.view.clone())
    }
}
