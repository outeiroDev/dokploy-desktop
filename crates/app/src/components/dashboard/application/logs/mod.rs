//! ≈ `components/dashboard/application/logs`: pestana "Logs".

pub mod show;

use gpui_kit::*;
use serde_json::Value;

use crate::router::Route;
use crate::utils::api;

/// Monta a pestana para o servizo da ruta (`Route::Service { kind, service_id, .. }`).
/// Le `appName` e `serverId` con `<router>.one` (vale para calquera tipo de servizo).
pub fn tab(route: &Route, window: &mut Window, cx: &mut App) -> AnyView {
    let Route::Service { kind, service_id, .. } = route else {
        unreachable!("pestana de servizo")
    };
    let (kind, id) = (*kind, service_id.clone());
    cx.new(|cx| {
        let loader = LogsTab { view: None };
        let request = api::call(cx, move |c| async move {
            let mut input = serde_json::Map::new();
            input.insert(kind.id_field().into(), id.clone().into());
            let data = c.query_with::<_, Value>(&format!("{}.one", kind.router()), &input).await?;
            Ok((data, id))
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok((data, id)) = request.await {
                let field = |k: &str| data.get(k).and_then(Value::as_str).map(str::to_string);
                let (app_name, server_id) = (field("appName").unwrap_or_default(), field("serverId"));
                this.update_in(cx, |this: &mut LogsTab, window, cx| {
                    this.view = Some(cx.new(|cx| show::ShowDockerLogs::new(app_name, server_id, Some(id), window, cx)));
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
        loader
    })
    .into()
}

struct LogsTab {
    view: Option<Entity<show::ShowDockerLogs>>,
}

impl Render for LogsTab {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().children(self.view.clone())
    }
}
