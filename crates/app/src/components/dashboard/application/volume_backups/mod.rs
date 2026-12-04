//! ≈ `components/dashboard/application/volume-backups`: pestana "Volume Backups" de
//! application e compose (`<ShowVolumeBackups id type serverId />`).

pub mod handle_volume_backups;
pub mod restore_volume_backups;
pub mod show_volume_backups;

use dokploy_api::routers;
use gpui_kit::*;

use crate::router::Route;
use crate::utils::api;

/// Monta a pestana para o servizo da ruta (`Route::Service { kind, service_id, .. }`).
pub fn tab(route: &Route, _window: &mut Window, cx: &mut App) -> AnyView {
    let Route::Service { kind, service_id, .. } = route else {
        unreachable!("a pestana Volume Backups só se monta en rutas de servizo")
    };
    let (kind, id) = (*kind, service_id.clone());
    cx.new(|cx| {
        let target = handle_volume_backups::Target {
            id: id.clone(),
            service_type: kind.router(),
        };
        let content = cx.new(|cx| show_volume_backups::ShowVolumeBackups::new(target, None, cx));
        // `serverId={data?.serverId}` sae de `<tipo>.one`.
        let request = api::call(cx, move |c| async move { routers::one(&c, kind, &id).await });
        let list = content.clone();
        cx.spawn(async move |_, cx| {
            if let Ok(service) = request.await {
                list.update(cx, |l, cx| l.set_server_id(service.server_id, cx));
            }
        })
        .detach();
        TabView { content }
    })
    .into()
}

struct TabView {
    content: Entity<show_volume_backups::ShowVolumeBackups>,
}

impl Render for TabView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // `<div className="flex flex-col gap-4 pt-2.5">`
        div().flex().flex_col().gap_4().pt_2p5().w_full().child(self.content.clone())
    }
}
