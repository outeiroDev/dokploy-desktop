//! apps/dokploy/server/api/routers/certificate.ts (router `certificates`)

use serde_json::{Value, json};

use crate::schema::certificate::{Certificate, CreateCertificate, UpdateCertificate};
use crate::{Client, Result};

/// `certificates.all` (co `server` de cada certificado).
pub async fn all(client: &Client) -> Result<Vec<Certificate>> {
    client.query("certificates.all").await
}

/// `certificates.one`
pub async fn one(client: &Client, certificate_id: &str) -> Result<Certificate> {
    client
        .query_with("certificates.one", &[("certificateId", certificate_id)])
        .await
}

/// `certificates.create`. En v0.31.8 devolve só o certificado (canary engade
/// `certificateConflicts`).
pub async fn create(client: &Client, input: &CreateCertificate) -> Result<()> {
    client.mutate::<_, Value>("certificates.create", input).await.map(drop)
}

/// `certificates.update`
pub async fn update(client: &Client, input: &UpdateCertificate) -> Result<()> {
    client.mutate::<_, Value>("certificates.update", input).await.map(drop)
}

/// `certificates.remove`
pub async fn remove(client: &Client, certificate_id: &str) -> Result<()> {
    client
        .mutate::<_, Value>("certificates.remove", &json!({ "certificateId": certificate_id }))
        .await
        .map(drop)
}
