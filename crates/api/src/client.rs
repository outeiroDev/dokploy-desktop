//! Transporte: `GET|POST <base>/api/<router>.<procedure>` coa cabeceira `x-api-key`.

use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Http(#[from] reqwest::Error),
    #[error("resposta JSON inválida: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Dokploy respondeu {status}: {body}")]
    Api { status: u16, body: String },
    /// WebSocket: erro de conexión ou peche co `reason` que manda Dokploy.
    #[error("{0}")]
    Ws(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// WebSocket aberto sobre a mesma conexión HTTP/1.1 de reqwest (mesmo TLS e auth).
pub type WebSocket = tokio_tungstenite::WebSocketStream<reqwest::Upgraded>;

#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    base: String,
    api_key: String,
}

impl Client {
    /// `base_url` é a URL do panel, p.ex. `https://dokploy.example.com`.
    pub fn new(base_url: impl Into<String>, api_key: impl Into<String>) -> Result<Self> {
        let http = reqwest::Client::builder()
            .user_agent(concat!("dokploy-desk/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(30))
            .build()?;
        let base = base_url.into();
        let base = base.trim_end_matches('/').trim_end_matches("/api").to_string();
        Ok(Self {
            http,
            base,
            api_key: api_key.into(),
        })
    }

    pub fn base_url(&self) -> &str {
        &self.base
    }

    pub(crate) fn api_key(&self) -> &str {
        &self.api_key
    }

    /// Query sen input.
    pub async fn query<T: DeserializeOwned>(&self, procedure: &str) -> Result<T> {
        self.query_with(procedure, &()).await
    }

    /// Query con input: vai como parámetros da URL (`?projectId=...`).
    pub async fn query_with<I, T>(&self, procedure: &str, input: &I) -> Result<T>
    where
        I: Serialize + ?Sized,
        T: DeserializeOwned,
    {
        let resp = self
            .http
            .get(self.url(procedure))
            .header("x-api-key", &self.api_key)
            .query(input)
            .send()
            .await?;
        parse(&check(resp).await?)
    }

    /// Mutation: input como corpo JSON.
    pub async fn mutate<I, T>(&self, procedure: &str, input: &I) -> Result<T>
    where
        I: Serialize + ?Sized,
        T: DeserializeOwned,
    {
        let resp = self
            .http
            .post(self.url(procedure))
            .header("x-api-key", &self.api_key)
            .json(input)
            .send()
            .await?;
        parse(&check(resp).await?)
    }

    /// Query pola ruta nativa de tRPC (`/api/trpc/<proc>?input=…`, con superjson).
    ///
    /// Para procedures que Dokploy non expón na API REST (`openapi.enabled: false`),
    /// como `settings.readStatsLogs`. Acepta a mesma `x-api-key`.
    pub async fn trpc_query<I, T>(&self, procedure: &str, input: &I) -> Result<T>
    where
        I: Serialize + ?Sized,
        T: DeserializeOwned,
    {
        let input = serde_json::to_string(&serde_json::json!({ "json": input }))?;
        let resp = self
            .http
            .get(format!("{}/api/trpc/{procedure}", self.base))
            .header("x-api-key", &self.api_key)
            .query(&[("input", input)])
            .send()
            .await?;
        parse_trpc(&check(resp).await?)
    }

    /// Como `trpc_query`, pero co `meta` de superjson (`{"values": {"from": ["Date"]}}`)
    /// para os campos `z.date()`, que van no `json` como texto ISO.
    pub async fn trpc_query_meta<I, T>(&self, procedure: &str, input: &I, meta: serde_json::Value) -> Result<T>
    where
        I: Serialize + ?Sized,
        T: DeserializeOwned,
    {
        let input = serde_json::to_string(&superjson(input, meta)?)?;
        let resp = self
            .http
            .get(format!("{}/api/trpc/{procedure}", self.base))
            .header("x-api-key", &self.api_key)
            .query(&[("input", input)])
            .send()
            .await?;
        parse_trpc(&check(resp).await?)
    }

    /// Mutation pola ruta nativa de tRPC (`POST /api/trpc/<proc>` con `{"json": input}`),
    /// para procedures que non están na API REST (p.ex. `forwardAuth.setPreviewEnabled`).
    pub async fn trpc_mutate<I, T>(&self, procedure: &str, input: &I) -> Result<T>
    where
        I: Serialize + ?Sized,
        T: DeserializeOwned,
    {
        let resp = self
            .http
            .post(format!("{}/api/trpc/{procedure}", self.base))
            .header("x-api-key", &self.api_key)
            .json(&serde_json::json!({ "json": input }))
            .send()
            .await?;
        parse_trpc(&check(resp).await?)
    }

    /// Mutation tRPC cun corpo `multipart/form-data` (p.ex. `application.dropDeployment`).
    /// `parts`: campos de texto; `file`: (campo, nome do ficheiro, bytes).
    pub async fn trpc_form<T: DeserializeOwned>(
        &self,
        procedure: &str,
        parts: &[(&str, &str)],
        file: (&str, &str, Vec<u8>),
    ) -> Result<T> {
        let boundary = format!("----dokploy-desk-{}", std::process::id());
        let mut body = Vec::new();
        for (name, value) in parts {
            body.extend_from_slice(
                format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
                    .as_bytes(),
            );
        }
        let (field, filename, bytes) = file;
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{filename}\"\r\nContent-Type: application/zip\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(&bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let resp = self
            .http
            .post(format!("{}/api/trpc/{procedure}", self.base))
            .header("x-api-key", &self.api_key)
            .header("content-type", format!("multipart/form-data; boundary={boundary}"))
            .timeout(Duration::from_secs(600))
            .body(body)
            .send()
            .await?;
        parse_trpc(&check(resp).await?)
    }

    /// Descarga un recurso externo (p.ex. o logo da organización), sen cabeceiras de auth.
    pub async fn fetch_bytes(&self, url: &str) -> Result<Vec<u8>> {
        let resp = self.http.get(url).send().await?.error_for_status()?;
        Ok(resp.bytes().await?.to_vec())
    }

    /// Abre un WebSocket do servidor de Dokploy (`/sandbox-exec?...`, `/listen-deployment?...`)
    /// coa cabeceira `x-api-key`, que `validateRequest` acepta igual que nas peticións HTTP.
    pub async fn websocket(&self, path_and_query: &str) -> Result<WebSocket> {
        use reqwest::header::{CONNECTION, UPGRADE};
        use tokio_tungstenite::tungstenite::handshake::client::generate_key;
        use tokio_tungstenite::tungstenite::protocol::Role;

        // O upgrade só funciona en HTTP/1.1, e sen o timeout global (a conexión vive moito).
        let http = reqwest::Client::builder()
            .user_agent(concat!("dokploy-desk/", env!("CARGO_PKG_VERSION")))
            .http1_only()
            .build()?;
        let resp = http
            .get(format!("{}{path_and_query}", self.base))
            .header("x-api-key", &self.api_key)
            .header(CONNECTION, "Upgrade")
            .header(UPGRADE, "websocket")
            .header("Sec-WebSocket-Version", "13")
            .header("Sec-WebSocket-Key", generate_key())
            .send()
            .await?;
        if resp.status() != reqwest::StatusCode::SWITCHING_PROTOCOLS {
            return Err(Error::Api {
                status: resp.status().as_u16(),
                body: resp.text().await.unwrap_or_default(),
            });
        }
        let upgraded = resp.upgrade().await?;
        Ok(tokio_tungstenite::WebSocketStream::from_raw_socket(upgraded, Role::Client, None).await)
    }

    fn url(&self, procedure: &str) -> String {
        format!("{}/api/{procedure}", self.base)
    }
}

async fn check(resp: reqwest::Response) -> Result<String> {
    let status = resp.status();
    let body = resp.text().await?;
    if status.is_success() {
        Ok(body)
    } else {
        Err(Error::Api {
            status: status.as_u16(),
            body,
        })
    }
}

/// `{"result":{"data":{"json": …}}}` (superjson) → `…`.
fn parse_trpc<T: DeserializeOwned>(body: &str) -> Result<T> {
    let mut value: serde_json::Value = serde_json::from_str(body)?;
    let data = value
        .pointer_mut("/result/data/json")
        .map(serde_json::Value::take)
        .unwrap_or(serde_json::Value::Null);
    Ok(serde_json::from_value(data)?)
}

/// Envoltorio de superjson: `{"json": input, "meta": meta}` (sen `meta` se vai baleiro).
fn superjson<I: Serialize + ?Sized>(input: &I, meta: serde_json::Value) -> Result<serde_json::Value> {
    let mut body = serde_json::json!({ "json": serde_json::to_value(input)? });
    let empty = meta.pointer("/values").and_then(|v| v.as_object()).is_none_or(|v| v.is_empty());
    if !empty {
        body["meta"] = meta;
    }
    Ok(body)
}

/// Moitas mutations responden co corpo baleiro: tratámolo como `null`.
fn parse<T: DeserializeOwned>(body: &str) -> Result<T> {
    let body = if body.trim().is_empty() { "null" } else { body };
    Ok(serde_json::from_str(body)?)
}

#[cfg(test)]
mod tests {
    use super::{parse_trpc, superjson};

    #[test]
    fn superjson_meta_only_with_values() {
        let v = superjson(&serde_json::json!({ "a": 1 }), serde_json::json!({ "values": {} })).unwrap();
        assert_eq!(v, serde_json::json!({ "json": { "a": 1 } }));
        let meta = serde_json::json!({ "values": { "from": ["Date"] } });
        let v = superjson(&serde_json::json!({ "from": "x" }), meta.clone()).unwrap();
        assert_eq!(v["meta"], meta);
    }

    #[test]
    fn unwraps_superjson_envelope() {
        let body = r#"{"result":{"data":{"json":{"data":[],"totalCount":3}}}}"#;
        let v: serde_json::Value = parse_trpc(body).unwrap();
        assert_eq!(v["totalCount"], 3);
    }
}
