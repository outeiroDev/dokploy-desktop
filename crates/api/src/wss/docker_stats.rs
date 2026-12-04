//! Cliente de `apps/dokploy/server/wss/docker-stats.ts` (`/listen-docker-stats-monitoring`).
//! O servidor manda unha mostra cada 1,3 s.

use futures::channel::mpsc::UnboundedSender;
use futures::StreamExt as _;
use serde::Deserialize;
use tokio_tungstenite::tungstenite::Message;

use crate::schema::monitoring::StatsSample;
use crate::{Client, Error, Result};

#[derive(Deserialize)]
struct Envelope {
    data: Option<StatsSample>,
}

/// Escoita as stats de `app_name` e envía cada mostra por `tx`.
///
/// Remata cando o servidor pecha: `Ok(())` sen motivo, `Err(Error::Ws(reason))` se
/// pechou cun (p.ex. "Container not running"), como o `ws.onclose` de Dokploy.
/// Tamén remata se o receptor de `tx` se solta.
pub async fn listen(
    client: &Client,
    app_name: &str,
    app_type: &str,
    service_id: Option<&str>,
    tx: UnboundedSender<StatsSample>,
) -> Result<()> {
    let mut query = vec![("appName", app_name), ("appType", app_type)];
    if let Some(id) = service_id {
        query.push(("serviceId", id));
    }
    let mut ws = super::connect(client, "/listen-docker-stats-monitoring", &query).await?;

    while let Some(msg) = ws.next().await {
        match msg.map_err(|e| Error::Ws(e.to_string()))? {
            Message::Text(text) => {
                // Mensaxes que non son JSON (p.ex. aviso de cloud) ignóranse coma en Dokploy.
                let Ok(Envelope { data: Some(sample) }) = serde_json::from_str::<Envelope>(&text) else {
                    continue;
                };
                if tx.unbounded_send(sample).is_err() {
                    return Ok(());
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
    Ok(())
}
