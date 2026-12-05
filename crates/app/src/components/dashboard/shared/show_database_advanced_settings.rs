//! ≈ `components/dashboard/shared/show-database-advanced-settings.tsx`: a pestana Advanced
//! das bases de datos.
//!
//! `ShowClusterSettings`, `ShowVolumes` e `ShowResources` son os de `application/advanced/`
//! e `AssignNetworks` o de `networks/`.

use dokploy_api::schema::ServiceKind;
use gpui_kit::*;

use super::rebuild_database::RebuildDatabase;
use crate::components::dashboard::application::advanced::cluster::show_cluster_settings::ShowClusterSettings;
use crate::components::dashboard::application::advanced::show_resources::ShowResources;
use crate::components::dashboard::application::advanced::volumes::show_volumes::ShowVolumes;
use crate::components::dashboard::application::advanced::ServiceData;
use crate::components::dashboard::networks::assign_networks::AssignNetworks;
use crate::components::dashboard::postgres::advanced::show_custom_command::ShowCustomCommand;

pub fn view(kind: ServiceKind, id: &str, window: &mut Window, cx: &mut App) -> AnyView {
    let custom_command = cx.new(|cx| ShowCustomCommand::new(kind, id, window, cx));
    let rebuild = cx.new(|_| RebuildDatabase::new(kind, id));
    let service = ServiceData::new(kind, id.to_string(), cx);
    // libsql non ten `ShowClusterSettings`.
    let cluster = (kind != ServiceKind::Libsql)
        .then(|| cx.new(|cx| ShowClusterSettings::new(service.clone(), window, cx)));
    let volumes = cx.new(|cx| ShowVolumes::new(service.clone(), cx));
    let networks = cx.new(|cx| AssignNetworks::new(service.clone(), window, cx));
    let resources = cx.new(|cx| ShowResources::new(service.clone(), window, cx));
    cx.new(|_| ShowDatabaseAdvancedSettings {
        custom_command,
        cluster,
        volumes,
        networks,
        resources,
        rebuild,
    })
    .into()
}

pub struct ShowDatabaseAdvancedSettings {
    custom_command: Entity<ShowCustomCommand>,
    cluster: Option<Entity<ShowClusterSettings>>,
    volumes: Entity<ShowVolumes>,
    networks: Entity<AssignNetworks>,
    resources: Entity<ShowResources>,
    rebuild: Entity<RebuildDatabase>,
}

impl Render for ShowDatabaseAdvancedSettings {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .w_full()
            .flex_col()
            .gap_5()
            .pt_2p5()
            .child(self.custom_command.clone())
            .children(self.cluster.clone())
            .child(self.volumes.clone())
            .child(self.networks.clone())
            .child(self.resources.clone())
            .child(self.rebuild.clone())
    }
}
