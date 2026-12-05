//! ≈ `components/dashboard/shared/show-database-advanced-settings.tsx`: a pestana Advanced
//! das bases de datos.
//!
//! `ShowClusterSettings`, `ShowVolumes` e `ShowResources` son os de `application/advanced/`;
//! `AssignNetworks` (`networks/`) segue pendente de portar.

use dokploy_api::schema::ServiceKind;
use gpui_kit::*;

use super::rebuild_database::RebuildDatabase;
use crate::components::dashboard::application::advanced::cluster::show_cluster_settings::ShowClusterSettings;
use crate::components::dashboard::application::advanced::show_resources::ShowResources;
use crate::components::dashboard::application::advanced::volumes::show_volumes::ShowVolumes;
use crate::components::dashboard::application::advanced::ServiceData;
use crate::components::dashboard::postgres::advanced::show_custom_command::ShowCustomCommand;
use crate::components::shared::placeholder::pending_from;
use crate::components::ui::card;
use crate::globals::color;

pub fn view(kind: ServiceKind, id: &str, window: &mut Window, cx: &mut App) -> AnyView {
    let custom_command = cx.new(|cx| ShowCustomCommand::new(kind, id, window, cx));
    let rebuild = cx.new(|_| RebuildDatabase::new(kind, id));
    let service = ServiceData::new(kind, id.to_string(), cx);
    // libsql non ten `ShowClusterSettings`.
    let cluster = (kind != ServiceKind::Libsql)
        .then(|| cx.new(|cx| ShowClusterSettings::new(service.clone(), window, cx)));
    let volumes = cx.new(|cx| ShowVolumes::new(service.clone(), cx));
    let resources = cx.new(|cx| ShowResources::new(service.clone(), window, cx));
    cx.new(|_| ShowDatabaseAdvancedSettings {
        custom_command,
        cluster,
        volumes,
        resources,
        rebuild,
    })
    .into()
}

pub struct ShowDatabaseAdvancedSettings {
    custom_command: Entity<ShowCustomCommand>,
    cluster: Option<Entity<ShowClusterSettings>>,
    volumes: Entity<ShowVolumes>,
    resources: Entity<ShowResources>,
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
        div()
            .flex()
            .w_full()
            .flex_col()
            .gap_5()
            .pt_2p5()
            .child(self.custom_command.clone())
            .children(self.cluster.clone())
            .child(self.volumes.clone())
            .child(pending("Networks", &["dashboard/networks/assign-networks.tsx"], cx))
            .child(self.resources.clone())
            .child(self.rebuild.clone())
    }
}
