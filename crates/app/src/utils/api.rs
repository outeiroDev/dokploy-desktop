//! ≈ `apps/dokploy/src/utils/api.ts`: o cliente da API accesible dende calquera compoñente.
//!
//! `reqwest` precisa tokio pero GPUI ten o seu propio executor, así que levantamos
//! un runtime de tokio aparte e esperamos o `JoinHandle` dende GPUI (é un future normal).
//!
//! Uso nun compoñente:
//! ```ignore
//! let request = api::call(cx, |c| async move { routers::project::all(&c).await });
//! cx.spawn(async move |this, cx| { let projects = request.await; ... }).detach();
//! ```

use std::future::Future;
use std::sync::Arc;

use dokploy_api::Client;
use gpui_kit::{App, Global, SharedString};

struct Api {
    client: Arc<Client>,
    runtime: tokio::runtime::Runtime,
}

impl Global for Api {}

pub fn init(client: Arc<Client>, cx: &mut App) {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("dokploy-tokio")
        .enable_all()
        .build()
        .expect("non se puido crear o runtime de tokio");
    cx.set_global(Api { client, runtime });
}

/// URL base do panel web (enlaces que abren no navegador).
pub fn base_url(cx: &App) -> String {
    cx.global::<Api>().client.base_url().to_string()
}

/// Executa unha chamada á API en tokio e devolve un future para esperar dende `cx.spawn`.
pub fn call<F, Fut, T>(cx: &App, f: F) -> impl Future<Output = anyhow::Result<T>> + use<F, Fut, T>
where
    F: FnOnce(Arc<Client>) -> Fut,
    Fut: Future<Output = dokploy_api::Result<T>> + Send + 'static,
    T: Send + 'static,
{
    let api = cx.global::<Api>();
    let handle = api.runtime.spawn(f(api.client.clone()));
    async move { Ok(handle.await??) }
}

/// Estado dunha query para pintar cargando / erro / datos.
pub enum Remote<T> {
    Loading,
    Ready(T),
    Failed(SharedString),
}

impl<T> From<anyhow::Result<T>> for Remote<T> {
    fn from(result: anyhow::Result<T>) -> Self {
        match result {
            Ok(value) => Self::Ready(value),
            Err(err) => Self::Failed(format!("{err:#}").into()),
        }
    }
}
