//! ≈ `components/dashboard/application/deployments`: pestana "Deployments".

pub mod cancel_queues;
pub mod clear_deployments;
pub mod kill_build;
pub mod refresh_token;
pub mod show_deployment;
pub mod show_deployments;
pub mod show_deployments_modal;

use gpui_kit::*;

use crate::components::dashboard::application::application_query::{self, ApplicationQuery};
use crate::router::Route;

/// Monta a pestana para o servizo da ruta (`Route::Service { kind, service_id, .. }`).
/// Para application colle `serverId` e `refreshToken` de `application.one`.
pub fn tab(route: &Route, _: &mut Window, cx: &mut App) -> AnyView {
    let Route::Service { kind, service_id, .. } = route else {
        unreachable!("pestana de servizo")
    };
    let kind: &'static str = kind.router();
    let id = service_id.clone();
    cx.new(|cx| DeploymentsTab::new(id, kind, cx)).into()
}

struct DeploymentsTab {
    query: Option<Entity<ApplicationQuery>>,
    view: Option<Entity<show_deployments::ShowDeployments>>,
    id: String,
    kind: &'static str,
    _sub: Option<Subscription>,
}

impl DeploymentsTab {
    fn new(id: String, kind: &'static str, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            query: None,
            view: None,
            id,
            kind,
            _sub: None,
        };
        if kind == "application" {
            let query = application_query::get(&this.id, cx);
            this._sub = Some(cx.observe(&query, |this, _, cx| this.sync(cx)));
            this.query = Some(query);
            this.sync(cx);
        } else {
            let (id, kind) = (this.id.clone(), this.kind);
            this.view = Some(cx.new(|cx| show_deployments::ShowDeployments::new(id, kind, None, None, cx)));
        }
        this
    }

    /// Crea a vista cando chegan os datos e mantén o `refreshToken` ao día.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let Some(app) = self.query.as_ref().and_then(|q| q.read(cx).data().cloned()) else {
            return;
        };
        match &self.view {
            Some(view) => view.update(cx, |v, cx| v.set_refresh_token(app.refresh_token.clone(), cx)),
            None => {
                let (id, kind) = (self.id.clone(), self.kind);
                self.view = Some(cx.new(|cx| {
                    show_deployments::ShowDeployments::new(id, kind, app.server_id.clone(), app.refresh_token.clone(), cx)
                }));
                cx.notify();
            }
        }
    }
}

impl Render for DeploymentsTab {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().children(self.view.clone())
    }
}
