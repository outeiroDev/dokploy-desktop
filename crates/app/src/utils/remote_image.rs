//! Caché de imaxes remotas (iconas de servizos que en Dokploy son un `<img src>`).
//!
//! `get` devolve a imaxe se xa está descargada e, se non, lánzaa en segundo plano;
//! as vistas que as usan observan `store(cx)` para repintar ao chegar.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::*;

use crate::utils::api;
use crate::utils::session::image_from_bytes;

#[derive(Default)]
pub struct RemoteImages {
    /// `None`: descargando ou fallou.
    images: HashMap<String, Option<Arc<Image>>>,
}

struct GlobalRemoteImages(Entity<RemoteImages>);

impl Global for GlobalRemoteImages {}

pub fn store(cx: &mut App) -> Entity<RemoteImages> {
    if let Some(g) = cx.try_global::<GlobalRemoteImages>() {
        return g.0.clone();
    }
    let store = cx.new(|_| RemoteImages::default());
    cx.set_global(GlobalRemoteImages(store.clone()));
    store
}

pub fn get(url: &str, cx: &mut App) -> Option<Arc<Image>> {
    let store = store(cx);
    if let Some(entry) = store.read(cx).images.get(url) {
        return entry.clone();
    }
    let url = url.to_string();
    store.update(cx, |s, cx| {
        s.images.insert(url.clone(), None);
        let request = api::call(cx, {
            let url = url.clone();
            move |c| async move { c.fetch_bytes(&url).await }
        });
        cx.spawn(async move |this, cx| {
            if let Ok(bytes) = request.await {
                this.update(cx, |s, cx| {
                    s.images.insert(url, image_from_bytes(bytes));
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    });
    None
}
