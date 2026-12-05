//! dokploy-desk: cliente desktop de Dokploy con GPUI.
//!
//! A estrutura de `src/` segue a de `apps/dokploy/src/` (ver README):
//! `routes/` ≈ `src/routes`, `components/` ≈ `src/components`, `utils/` ≈ `src/utils`.

mod assets;
mod components;
mod globals;
mod router;
mod routes;
mod utils;

use std::sync::Arc;

use gpui_kit::*;

use crate::router::{Route, Router};

fn main() -> anyhow::Result<()> {
    // De momento unha soa instancia por variables de entorno.
    // Seguinte paso: lista de instancias + API key no keyring do sistema.
    let url = std::env::var("DOKPLOY_URL")
        .map_err(|_| anyhow::anyhow!("falta DOKPLOY_URL (p.ex. https://dokploy.example.com)"))?;
    let key = std::env::var("DOKPLOY_API_KEY").map_err(|_| anyhow::anyhow!("falta DOKPLOY_API_KEY"))?;
    let client = Arc::new(dokploy_api::Client::new(url, key)?);

    // Deep link opcional: `dokploy-desk /dashboard/settings/ssh-keys`.
    let initial = std::env::args()
        .nth(1)
        .and_then(|path| Route::parse(&path))
        .unwrap_or(Route::Home);

    gpui_kit::application()
        .with_assets(assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            globals::init(cx);
            utils::api::init(client, cx);
            utils::session::init(cx);

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(size(px(1440.), px(900.)), cx)),
                ..Default::default()
            };
            let (window, _) = gpui_kit::open_window(options, cx, |window, cx| {
                let router = cx.new(|cx| Router::new(initial, window, cx));
                router::set_global(router.clone(), cx);
                router
            })
            .expect("non se puido abrir a ventá");
            utils::dev_script::run(window, cx);
            cx.activate(true);
        });
    Ok(())
}
