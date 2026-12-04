//! ≈ `apps/dokploy/src/components/dashboard/database/backups/`: backups programados e
//! restauración. Úsanos as bases de datos (agás redis) e os compose.

pub mod handle_backup;
pub mod restore_backup;
pub mod show_backup_files;
pub mod show_backups;

use gpui_kit::*;

use crate::router::Route;

/// Pestana Backups (`<ShowBackups id databaseType backupType />`) do servizo da ruta:
/// `backupType="compose"` se a ruta é dun compose, `"database"` no resto.
pub fn tab(route: &Route, _: &mut Window, cx: &mut App) -> AnyView {
    let Route::Service { kind, service_id, .. } = route else {
        unreachable!("a pestana Backups só existe en rutas de servizo")
    };
    let (kind, id) = (*kind, service_id.clone());
    let backups = cx.new(|cx| show_backups::ShowBackups::new(kind, &id, cx));
    cx.new(|_| BackupsTab { backups }).into()
}

/// `<div className="flex flex-col gap-4 pt-2.5">`
struct BackupsTab {
    backups: Entity<show_backups::ShowBackups>,
}

impl Render for BackupsTab {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().gap_4().pt_2p5().child(self.backups.clone())
    }
}
