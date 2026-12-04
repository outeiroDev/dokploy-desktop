//! ≈ `api.compose.one.useQuery({ composeId })` co caché de react-query: unha soa
//! entidade por compose que comparten a páxina e as súas tarxetas (`refetch()` /
//! `utils.compose.one.invalidate()` refrescan todas). Equivale a `application_query`.

use std::collections::HashMap;
use std::time::Duration;

use dokploy_api::routers::compose;
use dokploy_api::schema::compose::Compose;
use gpui_kit::*;
use serde_json::Value;

use crate::utils::api;

pub struct ComposeQuery {
    compose_id: String,
    data: Option<Compose>,
    /// A mesma resposta en JSON (para os compoñentes compartidos con application).
    raw: Option<Value>,
    error: Option<SharedString>,
    _poll: Task<()>,
}

#[derive(Default)]
struct Cache(HashMap<String, WeakEntity<ComposeQuery>>);

impl Global for Cache {}

/// A query de `compose_id` (créase se ninguén a ten aberta).
pub fn get(compose_id: &str, cx: &mut App) -> Entity<ComposeQuery> {
    if let Some(entity) = cx
        .try_global::<Cache>()
        .and_then(|c| c.0.get(compose_id))
        .and_then(WeakEntity::upgrade)
    {
        return entity;
    }
    let id = compose_id.to_string();
    let entity = cx.new(|cx| ComposeQuery::new(id, cx));
    let cache = cx.default_global::<Cache>();
    cache.0.retain(|_, weak| weak.upgrade().is_some());
    cache.0.insert(compose_id.to_string(), entity.downgrade());
    entity
}

impl ComposeQuery {
    fn new(compose_id: String, cx: &mut Context<Self>) -> Self {
        // A páxina reflicte o estado (`composeStatus`) mentres despregas: refresco cada 5 s.
        let poll = cx.spawn(async move |this, cx| {
            loop {
                if this.update(cx, |this, cx| this.refetch(cx)).is_err() {
                    break;
                }
                cx.background_executor().timer(Duration::from_secs(5)).await;
            }
        });
        Self {
            compose_id,
            data: None,
            raw: None,
            error: None,
            _poll: poll,
        }
    }

    pub fn data(&self) -> Option<&Compose> {
        self.data.as_ref()
    }

    pub fn raw(&self) -> Option<&Value> {
        self.raw.as_ref()
    }

    pub fn error(&self) -> Option<&SharedString> {
        self.error.as_ref()
    }

    /// Volve pedir `compose.one` e notifica aos observadores (só se cambiou algo).
    pub fn refetch(&mut self, cx: &mut Context<Self>) {
        let id = self.compose_id.clone();
        let request = api::call(cx, move |c| async move { compose::one_value(&c, &id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                match result.and_then(|raw| Ok((serde_json::from_value::<Compose>(raw.clone())?, raw))) {
                    Ok((data, raw)) => {
                        if this.raw.as_ref() == Some(&raw) && this.error.is_none() {
                            return;
                        }
                        this.data = Some(data);
                        this.raw = Some(raw);
                        this.error = None;
                    }
                    Err(err) => this.error = Some(format!("{err:#}").into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// `refetch()` dende calquera sitio con `&mut App`.
pub fn refetch(query: &Entity<ComposeQuery>, cx: &mut App) {
    query.update(cx, |q, cx| q.refetch(cx));
}
