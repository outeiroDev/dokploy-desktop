//! `apps/dokploy/server/api/routers/destination.ts`

use serde_json::{Value, json};

use crate::schema::destination::{Destination, DestinationInput};
use crate::{Client, Result};

pub async fn all(client: &Client) -> Result<Vec<Destination>> {
    client.query("destination.all").await
}

/// `destination.all` co tipo que usan os volume backups.
pub async fn all_volume(client: &Client) -> Result<Vec<crate::schema::volume_backup::Destination>> {
    client.query("destination.all").await
}

pub async fn one(client: &Client, destination_id: &str) -> Result<Destination> {
    client
        .query_with("destination.one", &[("destinationId", destination_id)])
        .await
}

pub async fn create(client: &Client, input: &DestinationInput) -> Result<()> {
    client.mutate::<_, Value>("destination.create", input).await.map(drop)
}

pub async fn update(client: &Client, input: &DestinationInput) -> Result<()> {
    client.mutate::<_, Value>("destination.update", input).await.map(drop)
}

pub async fn remove(client: &Client, destination_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("destination.remove", &json!({ "destinationId": destination_id }))
        .await
        .map(drop)
}

/// `destination.testConnection`: `rclone ls` contra o bucket (erro = fallo de conexión).
pub async fn test_connection(client: &Client, input: &DestinationInput) -> Result<()> {
    client
        .mutate::<_, Value>("destination.testConnection", input)
        .await
        .map(drop)
}
