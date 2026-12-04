//! ≈ `components/dashboard/shared/show-database-advanced-settings.tsx`: a pestana Advanced
//! das bases de datos.
//!
//! `ShowClusterSettings`, `ShowVolumes`, `ShowResources` (`application/advanced/`) e
//! `AssignNetworks` (`networks/`) pórtaos outra feature: mentres tanto queda un aviso no
//! seu sitio.

use dokploy_api::schema::ServiceKind;
use gpui_kit::*;

use super::rebuild_database::RebuildDatabase;
use crate::components::dashboard::postgres::advanced::show_custom_command::ShowCustomCommand;
use crate::components::shared::placeholder::pending_from;
use crate::components::ui::card;
use crate::globals::color;

pub fn view(kind: ServiceKind, id: &str, window: &mut Window, cx: &mut App) -> AnyView {
    let custom_command = cx.new(|cx| ShowCustomCommand::new(kind, id, window, cx));
    let rebuild = cx.new(|_| RebuildDatabase::new(kind, id));
    cx.new(|_| ShowDatabaseAdvancedSettings {
        kind,
        custom_command,
        rebuild,
    })
    .into()
}

pub struct ShowDatabaseAdvancedSettings {
    kind: ServiceKind,
    custom_command: Entity<ShowCustomCommand>,
    rebuild: Entity<RebuildDatabase>,
}

/// Tarxeta pendente de portar (doutra feature).
fn pending(title: &'static str, from: &'static [&'static str], cx: &App) -> Div {
    card::card()
        .bg(color::background())
        .child(card::card_header().child(div().text_xl().font_weight(FontWeight::MEDIUM).child(title)))
        .child(card::card_content().child(pending_from(from, cx)))
}

impl Render for ShowDatabaseAdvancedSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // libsql non ten `ShowClusterSettings`.
        let cluster = (self.kind != ServiceKind::Libsql)
            .then(|| pending("Cluster Settings", &["dashboard/application/advanced/cluster/show-cluster-settings.tsx"], cx));
        div()
            .flex()
            .w_full()
            .flex_col()
            .gap_5()
            .pt_2p5()
            .child(self.custom_command.clone())
            .children(cluster)
            .child(pending("Volumes", &["dashboard/application/advanced/volumes/show-volumes.tsx"], cx))
            .child(pending("Networks", &["dashboard/networks/assign-networks.tsx"], cx))
            .child(pending("Resources", &["dashboard/application/advanced/show-resources.tsx"], cx))
            .child(self.rebuild.clone())
    }
}
