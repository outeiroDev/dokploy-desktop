//! Cliente de `apps/dokploy/server/wss/drawer-logs.ts` (`/drawer-logs`): o `wsLink` de tRPC
//! polo que van as subscriptions (`<db>.deployWithLogs`, `backup.restoreBackupWithLogs`,
//! `transfer.start`...).
//!
//! Protocolo de tRPC v11 con superjson: mandamos
//! `{"id":1,"method":"subscription","params":{"path":…,"input":{"json":…}}}` e o servidor
//! responde `started`, unha mensaxe `data` por liña (`{"json":"…"}`) e `stopped` ao rematar.

use futures::channel::mpsc::UnboundedSender;
use futures::{SinkExt as _, StreamExt as _};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;

use crate::{Client, Error, Result};

/// Resultado dunha mensaxe do servidor.
#[derive(Debug, PartialEq)]
enum Event {
    Data(String),
    Stopped,
    Failed(String),
    Ignore,
}

/// Subscríbese a `path` e envía cada valor (texto) por `tx` ata que o servidor remate.
///
/// Devolve `Err` co `message` do erro de tRPC (p.ex. permisos). Se o receptor de `tx`
/// se solta, cancela a subscription (`subscription.stop`) e remata con `Ok(())`.
pub async fn subscribe(client: &Client, path: &str, input: &Value, tx: UnboundedSender<String>) -> Result<()> {
    let mut ws = super::connect(client, "/drawer-logs", &[]).await?;
    let request = json!({
        "id": 1,
        "jsonrpc": "2.0",
        "method": "subscription",
        "params": { "path": path, "input": { "json": input } },
    });
    ws.send(Message::text(request.to_string()))
        .await
        .map_err(|e| Error::Ws(e.to_string()))?;

    while let Some(msg) = ws.next().await {
        let text = match msg.map_err(|e| Error::Ws(e.to_string()))? {
            Message::Text(text) => text,
            Message::Close(_) => return Ok(()),
            _ => continue,
        };
        match parse(&text) {
            Event::Data(line) => {
                if tx.unbounded_send(line).is_err() {
                    let stop = json!({ "id": 1, "jsonrpc": "2.0", "method": "subscription.stop" });
                    let _ = ws.send(Message::text(stop.to_string())).await;
                    let _ = ws.close(None).await;
                    return Ok(());
                }
            }
            Event::Stopped => {
                let _ = ws.close(None).await;
                return Ok(());
            }
            Event::Failed(message) => {
                let _ = ws.close(None).await;
                return Err(Error::Ws(message));
            }
            Event::Ignore => {}
        }
    }
    Ok(())
}

/// Desenvolve o sobre de superjson (`{"json": …}`) se o hai.
fn unwrap_json(value: &Value) -> &Value {
    value.get("json").unwrap_or(value)
}

fn parse(text: &str) -> Event {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return Event::Ignore;
    };
    if let Some(error) = value.get("error") {
        let message = unwrap_json(error)
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("Subscription error");
        return Event::Failed(message.to_string());
    }
    let Some(result) = value.get("result") else {
        return Event::Ignore;
    };
    match result.get("type").and_then(Value::as_str) {
        Some("stopped") => Event::Stopped,
        Some("data") => match result.get("data").map(unwrap_json) {
            Some(Value::String(line)) => Event::Data(line.clone()),
            Some(Value::Null) | None => Event::Ignore,
            Some(other) => Event::Data(other.to_string()),
        },
        _ => Event::Ignore,
    }
}

#[cfg(test)]
mod tests {
    use super::{Event, parse};

    #[test]
    fn parses_trpc_messages() {
        assert_eq!(parse(r#"{"id":1,"result":{"type":"started"}}"#), Event::Ignore);
        assert_eq!(
            parse(r#"{"id":1,"result":{"type":"data","data":{"json":"Pulling image"}}}"#),
            Event::Data("Pulling image".into())
        );
        assert_eq!(parse(r#"{"id":1,"result":{"type":"stopped"}}"#), Event::Stopped);
        assert_eq!(
            parse(r#"{"id":1,"error":{"json":{"message":"UNAUTHORIZED","code":-32001}}}"#),
            Event::Failed("UNAUTHORIZED".into())
        );
    }
}

// --- Variantes de app-core (outra forma de resposta) ---

/// Subscríbese a `path` e envía cada dato (xa sen o sobre de superjson) por `tx`.
/// Remata cando o servidor manda `stopped`, pecha, ou se solta o receptor.
pub async fn subscribe_core(client: &Client, path: &str, input: &Value, tx: UnboundedSender<Value>) -> Result<()> {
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
