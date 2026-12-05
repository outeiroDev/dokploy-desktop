//! Cliente de `apps/dokploy/server/wss/docker-container-terminal.ts`
//! (`/docker-container-terminal`): `docker exec -it -w / <containerId> <shell>` nun pty,
//! local ou por SSH no servidor remoto. Protocolo en [`super::pty`].

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender};

use super::pty::{self, Input};
use crate::{Client, Result};

/// Parámetros da URL, os mesmos que monta `DockerTerminal` (`docker-terminal.tsx`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalQuery<'a> {
    pub container_id: &'a str,
    /// `activeWay`: a shell (`bash`, `sh`...; o servidor só acepta as de `isValidShell`).
    pub shell: &'a str,
    pub cols: u16,
    pub rows: u16,
    pub server_id: Option<&'a str>,
    pub service_id: Option<&'a str>,
}

impl TerminalQuery<'_> {
    /// `?containerId=…&activeWay=…&cols=…&rows=…[&serverId=…][&serviceId=…]`
    pub fn params(&self) -> Vec<(&'static str, String)> {
        let mut params = vec![
            ("containerId", self.container_id.to_string()),
            ("activeWay", self.shell.to_string()),
            ("cols", self.cols.to_string()),
            ("rows", self.rows.to_string()),
        ];
        if let Some(id) = self.server_id.filter(|s| !s.is_empty()) {
            params.push(("serverId", id.to_string()));
        }
        if let Some(id) = self.service_id.filter(|s| !s.is_empty()) {
            params.push(("serviceId", id.to_string()));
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
    let ws = super::connect(client, "/docker-container-terminal", &query).await?;
    pty::run(ws, input, output).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(q: &TerminalQuery<'_>) -> String {
        let params = q.params();
        let query: Vec<(&str, &str)> = params.iter().map(|(k, v)| (*k, v.as_str())).collect();
        super::super::url("https://dokploy.example.com", "/docker-container-terminal", &query)
            .unwrap()
            .to_string()
    }

    #[test]
    fn builds_url_like_docker_terminal() {
        let q = TerminalQuery {
            container_id: "abc123",
            shell: "bash",
            cols: 120,
            rows: 30,
            server_id: None,
            service_id: None,
        };
        assert_eq!(
            url(&q),
            "wss://dokploy.example.com/docker-container-terminal?containerId=abc123&activeWay=bash&cols=120&rows=30"
        );

        let q = TerminalQuery {
            shell: "sh",
            server_id: Some("srv1"),
            service_id: Some("app1"),
            ..q
        };
        assert_eq!(
            url(&q),
            "wss://dokploy.example.com/docker-container-terminal?containerId=abc123&activeWay=sh&cols=120&rows=30&serverId=srv1&serviceId=app1"
        );
    }

    #[test]
    fn skips_empty_server_and_service() {
        let q = TerminalQuery {
            container_id: "abc",
            shell: "sh",
            cols: 80,
            rows: 24,
            server_id: Some(""),
            service_id: Some(""),
        };
        let keys: Vec<&str> = q.params().iter().map(|(k, _)| *k).collect();
        assert_eq!(keys, ["containerId", "activeWay", "cols", "rows"]);
    }

    #[test]
    fn http_base_uses_ws() {
        let url = super::super::url("http://localhost:3000", "/terminal", &[("serverId", "local")]).unwrap();
        assert_eq!(url.as_str(), "ws://localhost:3000/terminal?serverId=local");
    }
}
