//! ≈ `components/dashboard/compose/advanced`: as tarxetas propias de compose na pestana
//! "Advanced" (`AddCommandCompose`, `IsolatedDeploymentTab`, `FreshVolumes`). A pestana
//! móntaa `application::advanced::tab`, que as mestura coas comúns (`ShowVolumes`,
//! `ShowImport`) e con `networks::assign_compose_networks` na orde de Dokploy.

pub mod add_command;
pub mod add_isolation;
pub mod fresh_volumes;
