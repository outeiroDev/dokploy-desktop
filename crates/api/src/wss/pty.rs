//! Protocolo común dos terminais de `apps/dokploy/server/wss/` (`/docker-container-terminal`
//! e `/terminal`): o servidor manda a saída do pty como texto e o cliente manda as teclas
//! tal cal. O resize vai pola mesma canle como JSON (`parseResizeMessage` en `utils.ts`):
//! as teclas nunca empezan por `{` cun JSON válido de tipo `resize`.

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender};
use futures::{SinkExt as _, StreamExt as _};
use tokio_tungstenite::tungstenite::Message;

use crate::{Error, Result};

/// Tamaño por defecto de `parseTerminalSize` (80x24); o servidor acepta 1..=1000.
pub const MAX_SIZE: u16 = 1000;

/// Mensaxe do cliente ao servidor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// Teclas ou texto pegado, que se escriben no pty.
    Data(String),
    /// `{"type":"resize","cols":…,"rows":…}`
    Resize { cols: u16, rows: u16 },
}

impl Input {
    /// O texto que vai no WebSocket.
    pub fn encode(&self) -> String {
        match self {
            Input::Data(text) => text.clone(),
            Input::Resize { cols, rows } => {
                serde_json::json!({ "type": "resize", "cols": cols, "rows": rows }).to_string()
            }
        }
    }
}

/// Recorta o tamaño ao rango que acepta o servidor (1..=1000).
pub fn clamp_size(cols: usize, rows: usize) -> (u16, u16) {
    let clamp = |n: usize| n.clamp(1, MAX_SIZE as usize) as u16;
    (clamp(cols), clamp(rows))
}

/// Mestura as dúas direccións ata que algunha remata:
/// - cada mensaxe do servidor (texto ou binario) vai como bytes por `output`;
/// - cada `Input` de `input` vai ao servidor.
///
/// Remata con `Ok(())` se o servidor pecha sen motivo ou se o cliente solta `input`/`output`
/// (pechando o WebSocket), e con `Err(Error::Ws(reason))` se pecha cun motivo
/// (p.ex. "Invalid shell specified" ou "Not authorized").
pub(crate) async fn run<S>(
    mut ws: tokio_tungstenite::WebSocketStream<S>,
    mut input: UnboundedReceiver<Input>,
    output: UnboundedSender<Vec<u8>>,
) -> Result<()>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    loop {
        tokio::select! {
            msg = ws.next() => {
                let bytes = match msg {
                    None => return Ok(()),
                    Some(Err(e)) => return Err(Error::Ws(e.to_string())),
                    Some(Ok(Message::Text(text))) => text.as_bytes().to_vec(),
                    Some(Ok(Message::Binary(bytes))) => bytes.to_vec(),
                    Some(Ok(Message::Close(frame))) => {
                        return match frame.map(|f| f.reason.to_string()).filter(|r| !r.is_empty()) {
                            Some(reason) => Err(Error::Ws(reason)),
                            None => Ok(()),
                        };
                    }
                    Some(Ok(_)) => continue,
                };
                if output.unbounded_send(bytes).is_err() {
                    let _ = ws.close(None).await;
                    return Ok(());
                }
            }
            next = input.next() => match next {
                Some(message) => ws
                    .send(Message::text(message.encode()))
                    .await
                    .map_err(|e| Error::Ws(e.to_string()))?,
                None => {
                    let _ = ws.close(None).await;
                    return Ok(());
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_input_like_dokploy() {
        assert_eq!(Input::Data("ls -la\r".into()).encode(), "ls -la\r");
        // `JSON.stringify({ type: "resize", cols, rows })` (`serde_json` con `preserve_order`).
        assert_eq!(Input::Resize { cols: 120, rows: 30 }.encode(), r#"{"type":"resize","cols":120,"rows":30}"#);
    }

    #[test]
    fn resize_is_valid_json_for_parse_resize_message() {
        let text = Input::Resize { cols: 80, rows: 24 }.encode();
        assert!(text.starts_with('{'));
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["type"], "resize");
        assert_eq!(v["cols"], 80);
        assert_eq!(v["rows"], 24);
    }

    #[test]
    fn clamps_size_to_server_range() {
        assert_eq!(clamp_size(0, 0), (1, 1));
        assert_eq!(clamp_size(80, 24), (80, 24));
        assert_eq!(clamp_size(5000, 1001), (1000, 1000));
    }
}
