//! Cliente de `apps/dokploy/server/wss/drawer-logs.ts` (`/drawer-logs`): o
//! `applyWSSHandler` de tRPC, polo que van as *subscriptions* (`transfer.start`...).
//!
//! Protocolo JSON-RPC de tRPC v11 con superjson: mandamos
//! `{"id":1,"method":"subscription","params":{"path","input":{"json":…}}}` e chegan
//! `{"id":1,"result":{"type":"data","data":{"json":…}}}` ata `{"type":"stopped"}`.

use futures::channel::mpsc::UnboundedSender;
use futures::{SinkExt as _, StreamExt as _};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;

use crate::{Client, Error, Result};

/// Subscríbese a `path` e envía cada dato (xa sen o sobre de superjson) por `tx`.
/// Remata cando o servidor manda `stopped`, pecha, ou se solta o receptor.
pub async fn subscribe(client: &Client, path: &str, input: &Value, tx: UnboundedSender<Value>) -> Result<()> {
    let mut ws = super::connect(client, "/drawer-logs", &[]).await?;
    let request = json!({
        "id": 1,
        "jsonrpc": "2.0",
        "method": "subscription",
        "params": { "path": path, "input": { "json": input } },
    });
    ws.send(Message::Text(request.to_string().into()))
        .await
        .map_err(|e| Error::Ws(e.to_string()))?;

    while let Some(msg) = ws.next().await {
        let text = match msg.map_err(|e| Error::Ws(e.to_string()))? {
            Message::Text(text) => text.to_string(),
            Message::Close(_) => break,
            _ => continue,
        };
        let Ok(value) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        if let Some(error) = value.get("error") {
            let message = error
                .pointer("/json/message")
                .or_else(|| error.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("Subscription error")
                .to_string();
            let _ = ws.close(None).await;
            return Err(Error::Ws(message));
        }
        let Some(result) = value.get("result") else { continue };
        match result.get("type").and_then(Value::as_str) {
            Some("data") => {
                let data = result.get("data").cloned().unwrap_or(Value::Null);
                let data = data.get("json").cloned().unwrap_or(data);
                if tx.unbounded_send(data).is_err() {
                    break;
                }
            }
            Some("stopped") => break,
            _ => {}
        }
    }
    let _ = ws.close(None).await;
    Ok(())
}
