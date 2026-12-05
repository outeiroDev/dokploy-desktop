//! Saídas dos routers de Docker (`docker`, `dockerImage`, `dockerVolume`,
//! `dockerDiskUsage`, `swarm`, `cluster`). Non son táboas: son o JSON que
//! devolve o CLI de Docker (`--format '{{json .}}'`) tal como o reenvía Dokploy.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

/// `docker.getContainers` (`packages/server/src/services/docker.ts`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Container {
    pub container_id: String,
    pub name: String,
    pub image: String,
    pub ports: String,
    pub state: String,
    pub status: String,
    #[serde(default)]
    pub server_id: Option<String>,
}

/// `dockerImage.getImages` (`docker images --format json`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Image {
    pub repository: String,
    pub tag: String,
    #[serde(rename = "ID")]
    pub id: String,
    #[serde(default)]
    pub size: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub created_since: String,
}

/// `dockerVolume.getVolumes` (`docker volume ls --format json`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Volume {
    pub name: String,
    #[serde(default)]
    pub driver: String,
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub mountpoint: String,
}

/// `dockerVolume.getVolumesSize`
#[derive(Debug, Clone, Deserialize)]
pub struct VolumeSize {
    pub name: String,
    #[serde(default)]
    pub size: Option<String>,
}

/// `dockerDiskUsage.getDiskUsage` (`docker system df`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskUsageItem {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub total_count: u64,
    #[serde(default)]
    pub active: u64,
    #[serde(default)]
    pub size: String,
    #[serde(default)]
    pub reclaimable: String,
}

/// `dockerDiskUsage.getBuildCache`
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildCacheEntry {
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub size: String,
    #[serde(default)]
    pub size_bytes: f64,
    #[serde(default)]
    pub created_since: String,
    #[serde(default)]
    pub last_used_since: String,
    #[serde(default)]
    pub usage_count: Value,
    #[serde(default)]
    pub in_use: bool,
    #[serde(default)]
    pub shared: bool,
}

/// `docker.getEvents`
#[derive(Debug, Clone, Default, Deserialize)]
pub struct DockerEvents {
    #[serde(default)]
    pub events: Vec<DockerEvent>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DockerEvent {
    #[serde(rename = "Type", default)]
    pub kind: Option<String>,
    #[serde(rename = "Action", default)]
    pub action: Option<String>,
    #[serde(rename = "Actor", default)]
    pub actor: Option<EventActor>,
    #[serde(default)]
    pub time: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EventActor {
    #[serde(rename = "ID", default)]
    pub id: Option<String>,
    #[serde(rename = "Attributes", default)]
    pub attributes: BTreeMap<String, String>,
}

/// `docker.getServerHealth`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ServerHealth {
    pub error: Option<String>,
    pub checked_at: Option<String>,
    pub containers: HealthContainers,
    pub resources: HealthResources,
    pub disk: HealthDisk,
    pub inotify: HealthInotify,
    pub docker_networks: HealthNetworks,
    pub reservation: Option<HealthReservation>,
    pub daemon_errors: Vec<String>,
    pub daemon_logs_window: Option<HealthWindow>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HealthContainers {
    pub container_count: u64,
    pub service_count: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HealthResources {
    pub mem_used_bytes: f64,
    pub mem_total_bytes: f64,
    pub cpu_count: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HealthDisk {
    pub used_bytes: f64,
    pub total_bytes: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HealthInotify {
    pub current_instances: u64,
    pub max_instances: u64,
    pub max_watches: u64,
    pub max_queued_events: u64,
    pub persisted: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HealthNetworks {
    pub count: u64,
    pub address_pools: Option<Value>,
    pub usage: Vec<NetworkUsage>,
    pub usage_error: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NetworkUsage {
    pub name: String,
    pub driver: String,
    pub subnet: Option<String>,
    pub containers_in_use: u64,
    pub capacity: Option<u64>,
    pub percent_used: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HealthReservation {
    pub memory_reserved_bytes: f64,
    pub cpu_reserved_nano_cpus: f64,
    pub app_count: u64,
    pub unsupported_compose_count: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HealthWindow {
    pub from_epoch: i64,
    pub to_epoch: i64,
}

/// `swarm.getNodes` (`docker node ls --format json`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SwarmNode {
    #[serde(rename = "ID")]
    pub id: String,
    #[serde(default)]
    pub hostname: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub availability: String,
    #[serde(default)]
    pub manager_status: String,
    #[serde(default)]
    pub engine_version: String,
    #[serde(rename = "TLSStatus", default)]
    pub tls_status: String,
}

/// `swarm.getNodeApps` (`docker service ls --format json`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SwarmService {
    #[serde(rename = "ID", default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub replicas: String,
    #[serde(default)]
    pub ports: String,
}

/// `swarm.getAppInfos` (`docker service ps --format json`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SwarmTask {
    #[serde(rename = "ID", default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub node: String,
    #[serde(default)]
    pub current_state: String,
    #[serde(default)]
    pub desired_state: String,
    #[serde(default)]
    pub error: String,
}

/// `swarm.getContainerStats` (`docker stats --no-stream`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct ContainerStat {
    #[serde(default)]
    pub name: String,
    #[serde(rename = "CPUPerc", default)]
    pub cpu_perc: String,
    #[serde(default)]
    pub mem_usage: String,
    #[serde(default)]
    pub mem_perc: String,
}

/// `cluster.getNodes` (`docker node inspect`): só os campos que pinta a táboa.
#[derive(Debug, Clone, Deserialize)]
pub struct ClusterNode {
    #[serde(rename = "ID")]
    pub id: String,
    #[serde(rename = "CreatedAt", default)]
    pub created_at: Option<String>,
    #[serde(rename = "Spec", default)]
    pub spec: Value,
    #[serde(rename = "Description", default)]
    pub description: Value,
    #[serde(rename = "Status", default)]
    pub status: Value,
    #[serde(rename = "ManagerStatus", default)]
    pub manager_status: Value,
    /// O inspect completo, para "Show Node Data".
    #[serde(flatten)]
    pub rest: BTreeMap<String, Value>,
}

/// `network.all` (`packages/server/src/db/schema/network.ts`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Network {
    pub network_id: String,
    pub name: String,
    #[serde(default)]
    pub driver: String,
    #[serde(default)]
    pub internal: bool,
    #[serde(default)]
    pub attachable: bool,
    #[serde(default)]
    pub ipam: Option<NetworkIpam>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub server_id: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct NetworkIpam {
    #[serde(default)]
    pub config: Vec<IpamConfig>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpamConfig {
    #[serde(default)]
    pub subnet: Option<String>,
    #[serde(default)]
    pub gateway: Option<String>,
    #[serde(default)]
    pub ip_range: Option<String>,
}

/// `server.withSSHKey`: só o que precisa o filtro de servidor.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerSummary {
    pub server_id: String,
    pub name: String,
    #[serde(default)]
    pub ip_address: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_shapes() {
        let nodes: Vec<SwarmNode> = serde_json::from_str(
            r#"[{"Availability":"Active","EngineVersion":"29.0.1","Hostname":"h","ID":"x","ManagerStatus":"Leader","Self":true,"Status":"Ready","TLSStatus":"Ready"}]"#,
        )
        .unwrap();
        assert_eq!(nodes[0].manager_status, "Leader");
        let du: Vec<DiskUsageItem> = serde_json::from_str(
            r#"[{"type":"Images","totalCount":44,"active":40,"size":"36.08GB","reclaimable":"2.383GB (6%)","sizeBytes":1.0}]"#,
        )
        .unwrap();
        assert_eq!(du[0].kind, "Images");
        let ev: DockerEvents = serde_json::from_str(
            r#"{"events":[{"Type":"container","Action":"exec_die","Actor":{"ID":"f6","Attributes":{"name":"db","exitCode":"0"}},"time":1796402961}],"fetchedAt":1}"#,
        )
        .unwrap();
        assert_eq!(ev.events[0].actor.as_ref().unwrap().attributes["name"], "db");
    }
}

/// Contedor de `docker.getContainersByAppNameMatch` / `getContainersByAppLabel`
/// (`{ containerId, name, state, status }`) e tarefa de `docker.getServiceContainersByAppName`
/// (engade `node`, `currentState` e `error`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppContainer {
    pub container_id: String,
    pub name: String,
    pub state: String,
    pub status: Option<String>,
    pub node: Option<String>,
    pub current_state: Option<String>,
    pub error: Option<String>,
}
