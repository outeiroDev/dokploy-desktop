//! O campo "Service Name" dos formularios de compose (`handle-domain.tsx`,
//! `handle-schedules.tsx`, `handle-volume-backups.tsx`): selector cos servizos de
//! `compose.loadServices` e os botóns Fetch (clona o repo) / Cache (último despregue).
//! Os dominios engaden ademais o botón "Manual" para escribir o nome a man.

use dokploy_api::routers::compose;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::color;
use crate::utils::api;

/// `CacheType` de `handle-domain.tsx`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CacheType {
    Fetch,
    Cache,
}

impl CacheType {
    fn as_str(self) -> &'static str {
        match self {
            Self::Fetch => "fetch",
            Self::Cache => "cache",
        }
    }
}

/// O valor cambiou (escollido no selector ou escrito a man).
pub struct Changed;

pub struct ComposeServices {
    compose_id: String,
    cache_type: CacheType,
    loading: bool,
    error: Option<SharedString>,
    select: Entity<SelectState<Vec<String>>>,
    /// Só nos dominios (`isManualInput`).
    manual: Option<Entity<InputState>>,
    is_manual: bool,
    value: String,
    _subscriptions: Vec<Subscription>,
    _load: Option<Task<()>>,
}

impl EventEmitter<Changed> for ComposeServices {}

impl ComposeServices {
    /// `allow_manual`: mostra o botón "Manual" (dominios).
    pub fn new(compose_id: String, allow_manual: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let select = cx.new(|cx| SelectState::new(Vec::<String>::new(), None, window, cx));
        let mut subscriptions = vec![cx.subscribe_in(
            &select,
            window,
            |this, _, event: &SelectEvent<Vec<String>>, _, cx| {
                let SelectEvent::Confirm(value) = event;
                this.value = value.clone().unwrap_or_default();
                cx.emit(Changed);
                cx.notify();
            },
        )];
        let manual = allow_manual.then(|| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder("Enter service name manually"));
            subscriptions.push(cx.subscribe(&input, |this, input, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    this.value = input.read(cx).value().to_string();
                    cx.emit(Changed);
                }
            }));
            input
        });
        let mut this = Self {
            compose_id,
            cache_type: CacheType::Cache,
            loading: false,
            error: None,
            select,
            manual,
            is_manual: false,
            value: String::new(),
            _subscriptions: subscriptions,
            _load: None,
        };
        this.load(window, cx);
        this
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    /// `form.reset({ serviceName })`
    pub fn set_value(&mut self, value: String, window: &mut Window, cx: &mut Context<Self>) {
        self.select.update(cx, |s, cx| s.set_selected_value(&value, window, cx));
        if let Some(manual) = &self.manual {
            manual.update(cx, |i, cx| i.set_value(value.clone(), window, cx));
        }
        self.value = value;
        cx.notify();
    }

    /// `api.compose.loadServices.useQuery({ composeId, type: cacheType })`
    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.loading = true;
        self.error = None;
        cx.notify();
        let (id, kind) = (self.compose_id.clone(), self.cache_type.as_str());
        let request = api::call(cx, move |c| async move { compose::load_services(&c, &id, kind).await });
        self._load = Some(cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.loading = false;
                match result {
                    Ok(services) => {
                        let value = this.value.clone();
                        this.select.update(cx, |s, cx| {
                            s.set_items(services, window, cx);
                            s.set_selected_value(&value, window, cx);
                        });
                    }
                    Err(err) => this.error = Some(api_message(&err).into()),
                }
                cx.notify();
            })
            .ok();
        }));
    }

    /// Fetch/Cache: se xa é o tipo activo volve pedir, se non cambia de tipo (e pide).
    fn use_cache_type(&mut self, kind: CacheType, window: &mut Window, cx: &mut Context<Self>) {
        self.cache_type = kind;
        self.load(window, cx);
    }

    fn toggle_manual(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_manual = !self.is_manual;
        if self.is_manual {
            // `field.onChange("")`
            if let Some(manual) = &self.manual {
                manual.update(cx, |i, cx| i.set_value("", window, cx));
            }
            self.value.clear();
            cx.emit(Changed);
        }
        cx.notify();
    }
}

/// Mensaxe dun erro da API: o `message` do JSON de tRPC se o hai.
pub fn api_message(err: &anyhow::Error) -> String {
    if let Some(dokploy_api::Error::Api { body, .. }) = err.downcast_ref::<dokploy_api::Error>()
        && let Ok(value) = serde_json::from_str::<serde_json::Value>(body)
        && let Some(message) = value.get("message").and_then(|m| m.as_str())
    {
        return message.to_string();
    }
    format!("{err:#}")
}

/// Botón secundario cunha icona e tooltip (`side="left" className="max-w-40"`).
fn tip_button(
    id: &'static str,
    tip: &'static str,
    loading: bool,
    child: impl IntoElement,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(SharedString::from(format!("{id}-tip")))
        .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
        .child(
            Button::new(id)
                .variant(Variant::Secondary)
                .loading(loading)
                .on_click(on_click)
                .when(!loading, |b| b.child(child)),
        )
}

impl Render for ComposeServices {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = color::muted_foreground();
        let control = match (&self.manual, self.is_manual) {
            (Some(manual), true) => Input::new(manual).h_10().w_full().into_any_element(),
            _ => Select::new(&self.select)
                .placeholder("Select a service name")
                .w_full()
                .into_any_element(),
        };
        let fetch_cache = (!self.is_manual).then(|| {
            div()
                .flex()
                .gap_2()
                .child(tip_button(
                    "services-fetch",
                    "Fetch: Will clone the repository and load the services",
                    self.loading,
                    icon(Lucide::RefreshCw).text_color(muted),
                    cx.listener(|this, _, window, cx| this.use_cache_type(CacheType::Fetch, window, cx)),
                ))
                .child(tip_button(
                    "services-cache",
                    "Cache: If you previously deployed this compose, it will read the services from the last deployment/fetch from the repository",
                    self.loading,
                    icon(Lucide::DatabaseZap).text_color(muted),
                    cx.listener(|this, _, window, cx| this.use_cache_type(CacheType::Cache, window, cx)),
                ))
        });
        let manual_button = self.manual.is_some().then(|| {
            let tip = if self.is_manual { "Switch to service selection" } else { "Enter service name manually" };
            tip_button(
                "services-manual",
                tip,
                false,
                if self.is_manual {
                    icon(Lucide::RefreshCw).text_color(muted).into_any_element()
                } else {
                    div().text_xs().text_color(muted).child("Manual").into_any_element()
                },
                cx.listener(|this, _, window, cx| this.toggle_manual(window, cx)),
            )
        });

        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Warning, e)))
            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child("Service Name"))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(control))
                    .children(fetch_cache)
                    .children(manual_button),
            )
    }
}
