//! ≈ `advanced/cluster/show-cluster-settings.tsx`: réplicas, rexistro (só application)
//! e o botón "Swarm Settings". Reutilizable polas bases de datos (`ServiceData` de calquera tipo).

use dokploy_api::routers::registry;
use dokploy_api::schema::ServiceKind;
use gpui_kit::component::input::InputState;
use gpui_kit::*;
use serde_json::{Map, Value};

use super::modify_swarm_settings;
use crate::components::dashboard::application::advanced::{ServiceData, reload, update_service};
use crate::components::dashboard::shared::form_select::{FormSelect, SelectOption};
use crate::components::dashboard::shared::layout;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, form};
use crate::globals::color;
use crate::router::{self, Route};
use crate::utils::api::{self, OnError};

pub struct ShowClusterSettings {
    service: Entity<ServiceData>,
    replicas: Entity<InputState>,
    replicas_error: Option<SharedString>,
    registry: Entity<FormSelect>,
    /// `api.registry.all` (`None` mentres carga).
    registries: Option<Vec<Value>>,
    /// Últimos `(replicas, registryId)` gardados: só se resetea o formulario se cambian.
    saved: Option<(i64, Option<String>)>,
    pending: bool,
    _observe: Subscription,
}

impl ShowClusterSettings {
    pub fn new(service: Entity<ServiceData>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe_in(&service, window, |this, _, window, cx| this.reset(window, cx));
        let registry = FormSelect::build("Select a registry", Vec::new(), cx);
        let mut this = Self {
            service,
            replicas: form::input_state("1", window, cx),
            replicas_error: None,
            registry,
            registries: None,
            saved: None,
            pending: false,
            _observe: observe,
        };
        if this.is_application(cx) {
            let request = api::call(cx, |c| async move { registry::all(&c).await });
            cx.spawn(async move |this, cx| {
                let list = request.await.unwrap_or_default();
                this.update(cx, |this, cx| {
                    let options: Vec<SelectOption> = list
                        .iter()
                        .map(|r| {
                            let s = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
                            SelectOption::new(s("registryId"), s("registryName"))
                        })
                        .chain([SelectOption::new("none", "None")])
                        .collect();
                    let label = format!("Registries ({})", list.len());
                    this.registry.update(cx, |s, cx| {
                        s.set_options(options, cx);
                        s.set_footer(Some(label.into()), cx);
                    });
                    this.registries = Some(list);
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        this.reset(window, cx);
        this
    }

    fn is_application(&self, cx: &App) -> bool {
        self.service.read(cx).kind == ServiceKind::Application
    }

    /// "Not on the whole `data`: the page polls it and a reset would wipe unsaved edits"
    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let service = self.service.read(cx);
        let Some(replicas) = service.field("replicas").and_then(Value::as_i64) else {
            return;
        };
        let registry_id = service.field("registryId").and_then(Value::as_str).map(str::to_string);
        let saved = (replicas, registry_id.clone());
        if self.saved.as_ref() == Some(&saved) {
            return;
        }
        self.saved = Some(saved);
        form::set_value(&self.replicas, replicas.max(1).to_string(), window, cx);
        self.registry.update(cx, |s, cx| s.set_value(registry_id.clone().unwrap_or_default(), cx));
        cx.notify();
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = form::value(&self.replicas, cx);
        let replicas = if text.trim().is_empty() { Some(0) } else { text.trim().parse::<i64>().ok() };
        let Some(replicas) = replicas.filter(|r| *r >= 1) else {
            self.replicas_error = Some(if replicas.is_none() {
                "Expected number, received nan".into()
            } else {
                "Replicas must be at least 1".into()
            });
            cx.notify();
            return;
        };
        self.replicas_error = None;
        let mut fields = Map::new();
        if self.is_application(cx) {
            let registry = self.registry.read(cx).selected().filter(|v| *v != "none").map(str::to_string);
            fields.insert("registryId".into(), registry.map(Value::String).unwrap_or(Value::Null));
        }
        fields.insert("replicas".into(), replicas.into());
        self.pending = true;
        cx.notify();
        let request = update_service(&self.service, fields, cx);
        api::mutate(
            request,
            "Command Updated",
            OnError::Toast("Error updating the command"),
            window,
            cx,
            |this, ok, _, cx| {
                this.pending = false;
                if ok {
                    reload(&this.service, cx);
                }
            },
        );
    }
}

impl Render for ShowClusterSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let application = self.is_application(cx);
        let no_registries = self.registries.as_ref().is_some_and(Vec::is_empty);
        let registry_section = if !application {
            None
        } else if no_registries {
            Some(
                div()
                    .pt_10()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_3()
                            .child(icon(Lucide::Server).size_8().text_color(color::muted_foreground()))
                            .child(
                                div()
                                    .text_base()
                                    .text_color(color::muted_foreground())
                                    .child("To use a cluster feature, you need to configure at least a registry first. Please, go to ")
                                    .child(
                                        div()
                                            .id("cluster-settings-link")
                                            .text_color(color::foreground())
                                            .cursor_pointer()
                                            .on_click(|_, window, cx| {
                                                router::navigate(
                                                    Route::Docker {
                                                        tab: Some("swarm".into()),
                                                        subtab: Some("nodes".into()),
                                                        server_id: None,
                                                    },
                                                    window,
                                                    cx,
                                                )
                                            })
                                            .child("Settings"),
                                    )
                                    .child(" to do so."),
                            ),
                    )
                    .into_any_element(),
            )
        } else {
            Some(
                form::field(
                    form::label("Select a registry"),
                    self.registry.clone(),
                    None,
                    None,
                )
                .into_any_element(),
            )
        };

        layout::card()
            .child(
                card::card_header()
                    .flex_row()
                    .justify_between()
                    .child(layout::header_text("Cluster Settings", "Modify swarm settings for the service."))
                    .child(modify_swarm_settings::trigger(self.service.clone())),
            )
            .child(
                card::card_content()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(alert_block(
                        AlertType::Info,
                        "Please remember to click Redeploy after modify the cluster settings to apply the changes.",
                    ))
                    .child(form::field(
                        form::label("Replicas"),
                        form::input(&self.replicas),
                        None,
                        self.replicas_error.clone(),
                    ))
                    .children(registry_section)
                    .child(
                        div().flex().justify_end().child(
                            Button::new("save-cluster")
                                .loading(self.pending)
                                .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                                .child("Save"),
                        ),
                    ),
            )
    }
}
