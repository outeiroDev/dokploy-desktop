//! `apps/dokploy/server/api/routers/registry.ts`

use serde_json::{Value, json};

use crate::schema::registry::{Registry, RegistryInput};
use crate::{Client, Result};

pub async fn all(client: &Client) -> Result<Vec<Value>> {
    client.query("registry.all").await
}

pub async fn one(client: &Client, registry_id: &str) -> Result<Registry> {
    client.query_with("registry.one", &[("registryId", registry_id)]).await
}

pub async fn create(client: &Client, input: &RegistryInput) -> Result<()> {
    client.mutate::<_, Value>("registry.create", input).await.map(drop)
}

pub async fn update(client: &Client, input: &RegistryInput) -> Result<()> {
    client.mutate::<_, Value>("registry.update", input).await.map(drop)
}

pub async fn remove(client: &Client, registry_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("registry.remove", &json!({ "registryId": registry_id }))
        .await
        .map(drop)
}

/// `registry.testRegistry`: `docker login` coas credenciais do formulario.
pub async fn test_registry(client: &Client, input: &RegistryInput) -> Result<bool> {
    client.mutate("registry.testRegistry", input).await
}

/// `registry.testRegistryById`: `docker login` co contrasinal gardado.
pub async fn test_registry_by_id(client: &Client, registry_id: &str, server_id: Option<&str>) -> Result<bool> {
    let mut input = json!({ "registryId": registry_id });
    if let Some(server_id) = server_id {
        input["serverId"] = json!(server_id);
    }
    client.mutate("registry.testRegistryById", &input).await
}
