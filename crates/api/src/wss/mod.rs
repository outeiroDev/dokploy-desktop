//! Clientes dos WebSockets de `apps/dokploy/server/wss/`.
//! Autentícanse coa mesma cabeceira `x-api-key` (`validateRequest` acéptaa).

pub mod docker_container_logs;
pub mod docker_stats;
pub mod drawer_logs;

use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;

use crate::{Client, Error, Result};

/// Abre `ws(s)://<host><path>?<query>` coa API key.
pub(crate) async fn connect(
    client: &Client,
    path: &str,
    query: &[(&str, &str)],
) -> Result<tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>> {
    let mut url = reqwest::Url::parse_with_params(&format!("{}{path}", client.base_url()), query)
        .map_err(|e| Error::Ws(e.to_string()))?;
    let scheme = if url.scheme() == "https" { "wss" } else { "ws" };
    url.set_scheme(scheme).map_err(|_| Error::Ws("URL inválida".into()))?;

    let mut request = url.as_str().into_client_request().map_err(|e| Error::Ws(e.to_string()))?;
    request.headers_mut().insert(
        "x-api-key",
        HeaderValue::from_str(client.api_key()).map_err(|e| Error::Ws(e.to_string()))?,
    );
    let (stream, _) = tokio_tungstenite::connect_async(request)
        .await
        .map_err(|e| Error::Ws(e.to_string()))?;
    Ok(stream)
}
