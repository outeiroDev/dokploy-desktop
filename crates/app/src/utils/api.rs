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
use gpui_kit::{App, Context, Global, SharedString, Window};

use crate::components::ui::sonner;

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

// --- Mutations ---

/// `error.message` dun erro da API: o `message` do corpo JSON se o hai.
pub fn error_message(err: &anyhow::Error) -> String {
    if let Some(dokploy_api::Error::Api { body, .. }) = err.downcast_ref::<dokploy_api::Error>()
        && let Ok(json) = serde_json::from_str::<serde_json::Value>(body)
        && let Some(message) = json
            .get("message")
            .or_else(|| json.pointer("/error/message"))
            .or_else(|| json.pointer("/error/json/message"))
            .and_then(serde_json::Value::as_str)
    {
        return message.to_string();
    }
    format!("{err:#}")
}


/// Toast de erro dunha mutation: texto fixo ou, con `None`, a mensaxe da API.
#[derive(Clone, Copy)]
pub enum OnError {
    Toast(&'static str),
    Message,
}

/// Executa unha mutation: toast de éxito/erro e `done(this, ok)` ao acabar
/// (limpar o `isPending`, recargar datos, pechar o diálogo...).
pub fn mutate<T: 'static>(
    request: impl Future<Output = anyhow::Result<()>> + 'static,
    success: impl Into<SharedString>,
    on_error: OnError,
    window: &mut Window,
    cx: &mut Context<T>,
    done: impl FnOnce(&mut T, bool, &mut Window, &mut Context<T>) + 'static,
) {
    let success = success.into();
    cx.spawn_in(window, async move |this, cx| {
        let result = request.await;
        this.update_in(cx, |this, window, cx| {
            let ok = result.is_ok();
            match result {
                Ok(()) => {
                    sonner::success(success, None, cx);
                }
                Err(err) => {
                    match on_error {
                        OnError::Toast(text) => sonner::error(text, cx),
                        OnError::Message => sonner::error(error_message(&err), cx),
                    };
                }
            }
            done(this, ok, window, cx);
            cx.notify();
        })
        .ok();
    })
    .detach();
}
