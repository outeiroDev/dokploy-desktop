//! Cliente da API de Dokploy.
//!
//! A estrutura segue a do repo de Dokploy para que se poida portar ficheiro a ficheiro:
//!
//! | aquí              | Dokploy                                        |
//! | ----------------- | ---------------------------------------------- |
//! | `routers/<x>.rs`  | `apps/dokploy/server/api/routers/<x>.ts`       |
//! | `schema/<x>.rs`   | `packages/server/src/db/schema/<x>.ts`         |
//! | `monitoring/`     | `packages/server/src/monitoring/`              |
//! | `wss/<x>.rs`      | `apps/dokploy/server/wss/<x>.ts` (lado cliente) |
//!
//! Cada procedure tRPC é unha función libre: `api.project.all` → `routers::project::all(&client)`.

mod client;
pub mod monitoring;
pub mod routers;
pub mod schema;
pub mod wss;

pub use client::{Client, Error, Result, WebSocket};
/// Mensaxes dos `WebSocket` (consola de sandbox, logs de despregues...).
pub use tokio_tungstenite::tungstenite::Message as WsMessage;
