//! Cliente de `apps/dokploy/server/wss/drawer-logs.ts` (`/drawer-logs`): o `wsLink` de tRPC
//! polo que van as `subscription` (restaurar backups con logs...). Esas procedures teñen
//! `openapi.enabled: false`, así que non hai equivalente REST.
//!
//! Protocolo de tRPC v11 sobre WebSocket con `superjson`:
//! envíase `{ id, method: "subscription", params: { path, input: { json } } }` e chegan
//! `{ id, result: { type: "started" | "data" | "stopped", data: { json } } }` ou `{ id, error }`.

use futures::channel::mpsc::UnboundedSender;
use futures::{SinkExt as _, StreamExt as _};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;

use crate::{Client, Error, Result};

/// Subscríbese a `path` con `input` e envía cada `string` emitida por `tx`.
/// Remata cando o servidor completa a subscrición (`stopped`), cando pecha o socket ou
/// cando se solta o receptor; un `error` de tRPC devólvese como `Error::Ws(message)`.
pub async fn subscribe(client: &Client, path: &str, input: Value, tx: UnboundedSender<String>) -> Result<()> {
    let mut ws = super::connect(client, "/drawer-logs", &[]).await?;
    let request = json!({
        "id": 1,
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
        match parse(&text) {
            Event::Data(line) => {
                if tx.unbounded_send(line).is_err() {
                    break;
                }
            }
            Event::Stopped => break,
            Event::Error(message) => {
                let _ = ws.close(None).await;
                return Err(Error::Ws(message));
            }
            Event::Other => {}
        }
    }
    let _ = ws.close(None).await;
    Ok(())
}

#[derive(Debug, PartialEq)]
enum Event {
    Data(String),
    Stopped,
    Error(String),
    Other,
}

fn parse(text: &str) -> Event {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return Event::Other;
    };
    if let Some(error) = value.get("error") {
        let message = error
            .pointer("/json/message")
            .or_else(|| error.get("message"))
            .and_then(Value::as_str)
            .unwrap_or("Subscription error");
        return Event::Error(message.to_string());
    }
    let Some(result) = value.get("result") else {
        return Event::Other;
    };
    match result.get("type").and_then(Value::as_str) {
        Some("data") => {
            let data = result.get("data").map(|d| d.get("json").unwrap_or(d));
            match data {
                Some(Value::String(s)) => Event::Data(s.clone()),
                Some(other) => Event::Data(other.to_string()),
                None => Event::Other,
            }
        }
        Some("stopped") => Event::Stopped,
        _ => Event::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::{Event, parse};

    #[test]
    fn parses_trpc_ws_messages() {
        assert_eq!(parse(r#"{"id":1,"result":{"type":"started"}}"#), Event::Other);
        assert_eq!(
            parse(r#"{"id":1,"result":{"type":"data","data":{"json":"📂 Backup File: x"}}}"#),
            Event::Data("📂 Backup File: x".into())
        );
        assert_eq!(parse(r#"{"id":1,"result":{"type":"stopped"}}"#), Event::Stopped);
        assert_eq!(
            parse(r#"{"id":1,"error":{"json":{"message":"FORBIDDEN","code":-32603}}}"#),
            Event::Error("FORBIDDEN".into())
        );
    }
}
