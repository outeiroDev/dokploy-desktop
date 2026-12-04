//! ≈ `api.application.one.useQuery({ applicationId })` co caché de react-query:
//! unha soa entidade por aplicación que comparten a páxina e as pestanas.
//!
//! A páxina de Dokploy refresca cada 5 s (`refetchInterval: 5000`); aquí a entidade
//! fai o mesmo mentres alguén a teña viva. `refetch` equivale a `refetch()` /
//! `utils.application.one.invalidate()`.

use std::collections::HashMap;
use std::time::Duration;

use dokploy_api::routers::application;
use dokploy_api::schema::application::Application;
use gpui_kit::*;

use crate::utils::api;

pub struct ApplicationQuery {
    application_id: String,
    data: Option<Application>,
    error: Option<SharedString>,
    _poll: Task<()>,
}

#[derive(Default)]
struct Cache(HashMap<String, WeakEntity<ApplicationQuery>>);

impl Global for Cache {}

/// A query de `application_id` (créase se ninguén a ten aberta).
pub fn get(application_id: &str, cx: &mut App) -> Entity<ApplicationQuery> {
    if let Some(entity) = cx
        .try_global::<Cache>()
        .and_then(|c| c.0.get(application_id))
        .and_then(WeakEntity::upgrade)
    {
        return entity;
    }
    let id = application_id.to_string();
    let entity = cx.new(|cx| ApplicationQuery::new(id, cx));
    let cache = cx.default_global::<Cache>();
    cache.0.retain(|_, weak| weak.upgrade().is_some());
    cache.0.insert(application_id.to_string(), entity.downgrade());
    entity
}

impl ApplicationQuery {
    fn new(application_id: String, cx: &mut Context<Self>) -> Self {
        let poll = cx.spawn(async move |this, cx| {
            loop {
                if this.update(cx, |this, cx| this.refetch(cx)).is_err() {
                    break;
                }
                cx.background_executor().timer(Duration::from_secs(5)).await;
            }
        });
        Self {
            application_id,
            data: None,
            error: None,
            _poll: poll,
        }
    }

    pub fn data(&self) -> Option<&Application> {
        self.data.as_ref()
    }

    pub fn error(&self) -> Option<&SharedString> {
        self.error.as_ref()
    }

    /// Volve pedir `application.one` e notifica aos observadores.
    pub fn refetch(&mut self, cx: &mut Context<Self>) {
        let id = self.application_id.clone();
        let request = api::call(cx, move |c| async move { application::one(&c, &id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(app) => {
                        this.data = Some(app);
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

    /// `utils.application.one.setData`: aplica un cambio local antes do refetch.
    pub fn update_local(&mut self, f: impl FnOnce(&mut Application), cx: &mut Context<Self>) {
        if let Some(app) = self.data.as_mut() {
            f(app);
            cx.notify();
        }
    }
}

/// `refetch()` dende calquera sitio con `&mut App`.
pub fn refetch(query: &Entity<ApplicationQuery>, cx: &mut App) {
    query.update(cx, |q, cx| q.refetch(cx));
}
