//! Cliente de `apps/dokploy/server/wss/terminal.ts` (`/terminal`): shell SSH no servidor.
//! `serverId=local` é o propio servidor de Dokploy, que precisa `port` e `username`
//! (os de "Connection settings", `local-server-config.tsx`). Protocolo en [`super::pty`].

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender};

use super::pty::{self, Input};
use crate::{Client, Result};

/// `serverId` do servidor de Dokploy.
pub const LOCAL_SERVER_ID: &str = "local";

/// Parámetros da URL, os mesmos que monta `Terminal` (`settings/web-server/terminal.tsx`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalQuery<'a> {
    /// Id do servidor remoto, ou [`LOCAL_SERVER_ID`].
    pub server_id: &'a str,
    pub cols: u16,
    pub rows: u16,
    /// Só para `local`: porto e usuario SSH.
    pub local: Option<(u16, &'a str)>,
}

impl TerminalQuery<'_> {
    /// `?serverId=…&cols=…&rows=…[&port=…&username=…]`
    pub fn params(&self) -> Vec<(&'static str, String)> {
        let mut params = vec![
            ("serverId", self.server_id.to_string()),
            ("cols", self.cols.to_string()),
            ("rows", self.rows.to_string()),
        ];
        if self.server_id == LOCAL_SERVER_ID
            && let Some((port, username)) = self.local
        {
            params.push(("port", port.to_string()));
            params.push(("username", username.to_string()));
        }
        params
    }
}

/// Conecta e mestura `input` (teclas e resize) coa saída do pty (`output`) ata que un lado pecha.
pub async fn connect(
    client: &Client,
    q: &TerminalQuery<'_>,
    input: UnboundedReceiver<Input>,
    output: UnboundedSender<Vec<u8>>,
) -> Result<()> {
    let params = q.params();
    let query: Vec<(&str, &str)> = params.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let ws = super::connect(client, "/terminal", &query).await?;
    pty::run(ws, input, output).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(q: &TerminalQuery<'_>) -> String {
        let params = q.params();
        let query: Vec<(&str, &str)> = params.iter().map(|(k, v)| (*k, v.as_str())).collect();
        super::super::url("https://dokploy.example.com", "/terminal", &query)
            .unwrap()
            .to_string()
    }

    #[test]
    fn remote_server_url() {
        let q = TerminalQuery {
            server_id: "srv1",
            cols: 100,
            rows: 25,
            local: Some((22, "root")),
        };
        assert_eq!(url(&q), "wss://dokploy.example.com/terminal?serverId=srv1&cols=100&rows=25");
    }

    #[test]
    fn local_server_url_has_port_and_username() {
        let q = TerminalQuery {
            server_id: LOCAL_SERVER_ID,
            cols: 80,
            rows: 24,
            local: Some((2222, "deploy user")),
        };
        assert_eq!(
            url(&q),
            "wss://dokploy.example.com/terminal?serverId=local&cols=80&rows=24&port=2222&username=deploy+user"
        );
    }
}
