//! ≈ `components/dashboard/application/rollbacks/show-rollback-settings.tsx`:
//! diálogo "Rollback Settings" (activar rollbacks e o rexistro onde gardar as imaxes).

use dokploy_api::routers::{application, registry};
use dokploy_api::schema::application::RegistryOption;
use gpui_kit::component::WindowExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::json;

use crate::components::dashboard::application::application_query::{self, ApplicationQuery};
use crate::components::dashboard::application::form;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::select::Select;
use crate::components::ui::sonner;
use crate::globals::color;
use crate::router::{self, Route, Settings};
use crate::utils::api;

pub struct ShowRollbackSettings {
    application_id: String,
    query: Entity<ApplicationQuery>,
    active: bool,
    registries: Option<Vec<RegistryOption>>,
    registry: Entity<Select>,
    registry_error: bool,
    pending: bool,
}

pub fn open(application_id: String, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| ShowRollbackSettings::new(application_id, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(512.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Rollback Settings"))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child("Configure how rollbacks work for this application"),
                    ),
            )
            .child(view.clone())
    });
}

impl ShowRollbackSettings {
    fn new(application_id: String, cx: &mut Context<Self>) -> Self {
        let query = application_query::get(&application_id, cx);
        let app = query.read(cx).data().cloned().unwrap_or_default();
        let current = app.rollback_registry_id.clone().unwrap_or_else(|| "none".into());
        let registry = cx.new(|_| Select::new(current, 464.).placeholder("Select a registry").options([("none", "None")]));
        let request = api::call(cx, |c| async move { registry::all(&c).await });
        cx.spawn(async move |this, cx| {
            let list: Vec<RegistryOption> = request
                .await
                .unwrap_or_default()
                .into_iter()
                .filter_map(|v| serde_json::from_value(v).ok())
                .collect();
            this.update(cx, |this, cx| {
                let mut options = vec![("none".to_string(), "None".to_string())];
                options.extend(list.iter().map(|r| (r.registry_id.clone(), r.registry_name.clone())));
                this.registry.update(cx, |s, cx| s.set_options(options, cx));
                this.registries = Some(list);
                cx.notify();
            })
            .ok();
        })
        .detach();
        Self {
            application_id,
            query,
            active: app.rollback_active.unwrap_or(false),
            registries: None,
            registry,
            registry_error: false,
            pending: false,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let registry = self.registry.read(cx).value().to_string();
        // `superRefine`: con rollbacks activos o rexistro é obrigatorio.
        self.registry_error = self.active && (registry.is_empty() || registry == "none");
        if self.registry_error || self.pending {
            cx.notify();
            return;
        }
        let input = json!({
            "applicationId": self.application_id,
            "rollbackActive": self.active,
            "rollbackRegistryId": if registry.is_empty() || registry == "none" { None } else { Some(registry) },
        });
        self.pending = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { application::update(&c, &input).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Rollback settings updated", None, cx);
                        window.close_dialog(cx);
                        application_query::refetch(&this.query, cx);
                    }
                    Err(_) => {
                        sonner::error("Failed to update rollback settings", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ShowRollbackSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let no_registries = self.registries.as_ref().is_none_or(Vec::is_empty);
        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(alert_block(
                AlertType::Info,
                "Having rollbacks enabled increases storage usage. Be careful with this option. Note that manually cleaning the cache may delete rollback images, making them unavailable for future rollbacks.",
            ))
            .child(form::switch_card(
                "rollback-active",
                "Enable Rollbacks",
                "Allow rolling back to previous deployments",
                self.active,
                false,
                cx.listener(|this, _, _, cx| {
                    this.active = !this.active;
                    cx.notify();
                }),
            ))
            .when(self.active, |el| {
                el.child(
                    form::item()
                        .child(form::label("Rollback Registry"))
                        .child(self.registry.clone())
                        .when(no_registries, |el| {
                            el.child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap_1()
                                    .text_sm()
                                    .text_color(color::amber_500())
                                    .child("No registries available. Please")
                                    .child(
                                        div()
                                            .id("configure-registry")
                                            .underline()
                                            .font_weight(FontWeight::MEDIUM)
                                            .cursor_pointer()
                                            .on_click(|_, window, cx| {
                                                window.close_dialog(cx);
                                                router::navigate(Route::Settings(Settings::Registry), window, cx)
                                            })
                                            .child("configure a registry"),
                                    )
                                    .child("first to enable rollbacks."),
                            )
                        })
                        .when(!no_registries, |el| {
                            el.child(form::description("Select a registry where rollback images will be stored."))
                        })
                        .when(self.registry_error, |el| {
                            el.child(form::message("Registry is required when rollbacks are enabled"))
                        }),
                )
            })
            .child(
                Button::new("save-rollback-settings")
                    .full_width()
                    .loading(self.pending)
                    .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                    .child("Save Settings"),
            )
    }
}
