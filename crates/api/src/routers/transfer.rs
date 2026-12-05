//! `apps/dokploy/server/api/routers/transfer.ts`

use futures::channel::mpsc::UnboundedSender;
use serde_json::json;

use crate::{Client, Result};

/// `transfer.start` (subscription por `/drawer-logs`): move o servizo a outro servidor e
/// envía cada liña de log. `target_server_id = None` é o servidor de Dokploy.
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
