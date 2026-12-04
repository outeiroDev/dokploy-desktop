//! Cliente de `apps/dokploy/server/wss/docker-container-logs.ts` (`/docker-container-logs`):
//! `docker logs --follow` dun contedor (ou dun servizo swarm), en anacos de texto.

use futures::StreamExt as _;
use futures::channel::mpsc::UnboundedSender;
use tokio_tungstenite::tungstenite::Message;

use crate::{Client, Error, Result};

/// Parámetros da URL, os mesmos que manda `DockerLogsId`.
pub struct LogsQuery<'a> {
    pub container_id: &'a str,
    pub tail: u32,
    /// `all`, `1h`, `6h`, `24h`, `168h`, `720h`
    pub since: &'a str,
    pub search: &'a str,
    /// `native` ou `swarm`
    pub run_type: &'a str,
    pub server_id: Option<&'a str>,
    pub service_id: Option<&'a str>,
}

/// Envía cada mensaxe por `tx` ata que o servidor pecha ou se solta o receptor.
/// Un peche con motivo (p.ex. "Invalid container ID format") vólvese `Err(Error::Ws)`.
pub async fn listen(client: &Client, q: &LogsQuery<'_>, tx: UnboundedSender<String>) -> Result<()> {
    let tail = q.tail.to_string();
    let mut query = vec![
        ("containerId", q.container_id),
        ("tail", tail.as_str()),
        ("since", q.since),
        ("search", q.search),
        ("runType", q.run_type),
    ];
    if let Some(id) = q.server_id.filter(|s| !s.is_empty()) {
        query.push(("serverId", id));
    }
    if let Some(id) = q.service_id.filter(|s| !s.is_empty()) {
        query.push(("serviceId", id));
    }
    let mut ws = super::connect(client, "/docker-container-logs", &query).await?;
    while let Some(msg) = ws.next().await {
        match msg.map_err(|e| Error::Ws(e.to_string()))? {
            Message::Text(text) => {
                if tx.unbounded_send(text.to_string()).is_err() {
                    break;
                }
            }
            Message::Binary(bytes) => {
                if tx.unbounded_send(String::from_utf8_lossy(&bytes).into_owned()).is_err() {
                    break;
                }
            }
            Message::Close(frame) => {
                return match frame.map(|f| f.reason.to_string()).filter(|r| !r.is_empty()) {
                    Some(reason) => Err(Error::Ws(reason)),
                    None => Ok(()),
                };
            }
            _ => {}
        }
    }
    let _ = ws.close(None).await;
    Ok(())
}
