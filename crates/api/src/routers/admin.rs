//! `apps/dokploy/server/api/routers/admin.ts`

use serde_json::{Value, json};

use crate::schema::server::MetricsConfig;
use crate::{Client, Result};

/// `admin.setupMonitoring`: monitorización do servidor de Dokploy.
pub async fn setup_monitoring(client: &Client, metrics_config: &MetricsConfig) -> Result<()> {
    client
        .mutate::<_, Value>("admin.setupMonitoring", &json!({ "metricsConfig": metrics_config }))
        .await
        .map(drop)
}
