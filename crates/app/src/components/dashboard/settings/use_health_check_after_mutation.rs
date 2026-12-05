//! ≈ `hooks/use-health-check-after-mutation.ts`: tras unha mutation que reinicia un servizo
//! (Traefik, o propio Dokploy), espera un pouco e consulta a saúde do panel ata que
//! responda; entón mostra o toast de éxito.
//!
//! Dokploy consulta `/api/health`; aquí `settings.health`, que fai o mesmo (`SELECT 1`)
//! e pasa polo mesmo Traefik.

use std::future::Future;
use std::time::Duration;

use dokploy_api::routers::settings;
use gpui_kit::*;

use crate::components::ui::sonner;
use crate::utils::api;

/// Opcións do hook (`initialDelay`, `pollInterval`, `successMessage`).
#[derive(Clone)]
pub struct Options {
    pub initial_delay: Duration,
    pub poll_interval: Duration,
    pub success_message: SharedString,
}

impl Options {
    /// Valores por defecto de Dokploy: 5 s de espera e consulta cada 2 s.
    pub fn new(success_message: impl Into<SharedString>) -> Self {
        Self {
            initial_delay: Duration::from_millis(5000),
            poll_interval: Duration::from_millis(2000),
            success_message: success_message.into(),
        }
    }

    pub fn poll_interval(mut self, ms: u64) -> Self {
        self.poll_interval = Duration::from_millis(ms);
        self
    }
}

/// `execute(mutationFn)`: se a mutation falla devolve o erro sen consultar a saúde.
pub async fn execute<T>(
    cx: &mut AsyncApp,
    mutation: impl Future<Output = anyhow::Result<T>>,
    options: Options,
) -> anyhow::Result<T> {
    let result = mutation.await?;
    cx.background_executor().timer(options.initial_delay).await;
    loop {
        let request = cx.update(|cx| api::call(cx, |c| async move { settings::health(&c).await }));
        if request.await.is_ok() {
            break;
        }
        cx.background_executor().timer(options.poll_interval).await;
    }
    cx.update(|cx| sonner::success(options.success_message.clone(), None, cx));
    Ok(result)
}
