//! `apps/dokploy/server/api/routers/transfer.ts`

use futures::channel::mpsc::UnboundedSender;

use crate::{Client, Result};
use serde_json::{Value, json};


/// `transfer.start` (subscription por `/drawer-logs`). `target_server_id = None` é o servidor de Dokploy.
pub async fn start(
    client: &Client,
    service_type: &str,
    service_id: &str,
    target_server_id: Option<&str>,
    remove_source_data: bool,
    tx: UnboundedSender<String>,
) -> Result<()> {
    let input = json!({
        "serviceType": service_type,
        "serviceId": service_id,
        "targetServerId": target_server_id,
        "removeSourceData": remove_source_data,
    });
    crate::wss::drawer_logs::subscribe(client, "transfer.start", &input, tx).await
}

/// `transfer.start` (subscription): move o servizo a outro servidor e envía cada liña de log.
/// `target_server_id = None` = o servidor de Dokploy.
pub async fn start_core(
    client: &Client,
    service_type: &str,
    service_id: &str,
    target_server_id: Option<&str>,
    remove_source_data: bool,
    tx: UnboundedSender<String>,
) -> Result<()> {
    let input = json!({
        "serviceType": service_type,
        "serviceId": service_id,
        "targetServerId": target_server_id,
        "removeSourceData": remove_source_data,
    });
    let (raw_tx, mut raw_rx) = futures::channel::mpsc::unbounded::<Value>();
    let forward = async move {
        use futures::StreamExt as _;
        while let Some(value) = raw_rx.next().await {
            let line = match value {
                Value::String(s) => s,
                other => other.to_string(),
            };
            if tx.unbounded_send(line).is_err() {
                break;
            }
        }
    };
    let (result, ()) = futures::join!(
        crate::wss::drawer_logs::subscribe_core(client, "transfer.start", &input, raw_tx),
        forward
    );
    result
}
