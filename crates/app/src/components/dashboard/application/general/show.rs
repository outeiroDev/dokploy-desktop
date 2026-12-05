//! ≈ `components/dashboard/application/general/show.tsx`: tarxeta "Deploy Settings"
//! (Deploy, Reload, Rebuild, Start/Stop, terminal, Autodeploy e Clean Cache), e
//! debaixo `ShowProviderForm` e `ShowBuildChooseForm`.

use dokploy_api::routers::application;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::generic::show::ShowProviderForm;
use crate::components::dashboard::application::application_query::{self, ApplicationQuery};
use crate::components::dashboard::application::build::show::ShowBuildChooseForm;
use crate::components::dashboard::settings::web_server::docker_terminal_modal;
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, sonner, switch};
use crate::globals::{color, radius};
use crate::router::{self, Route};
use crate::utils::{api, session};

pub struct ShowGeneralApplication {
    route: Route,
    application_id: String,
    query: Entity<ApplicationQuery>,
    provider: Entity<ShowProviderForm>,
    build: Entity<ShowBuildChooseForm>,
    reloading: bool,
    starting: bool,
    stopping: bool,
    _subs: Vec<Subscription>,
}

/// As accións de despregue (mesmo texto de éxito/erro que en Dokploy).
#[derive(Clone, Copy)]
enum Action {
    Deploy,
    Reload,
    Rebuild,
    Start,
    Stop,
}

impl ShowGeneralApplication {
    pub fn new(route: Route, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let Route::Service { service_id, .. } = &route else {
            unreachable!("pestana de servizo")
        };
        let application_id = service_id.clone();
        let query = application_query::get(&application_id, cx);
        let provider = cx.new(|cx| ShowProviderForm::new(application_id.clone(), window, cx));
        let build = cx.new(|cx| ShowBuildChooseForm::new(application_id.clone(), window, cx));
        Self {
            _subs: vec![
                cx.observe(&query, |_, _, cx| cx.notify()),
                cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
            ],
            route,
            application_id,
            query,
            provider,
            build,
            reloading: false,
            starting: false,
            stopping: false,
        }
    }

    fn run(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.application_id.clone();
        let app_name = self.query.read(cx).data().map(|d| d.app_name.clone()).unwrap_or_default();
        match action {
            Action::Reload => self.reloading = true,
            Action::Start => self.starting = true,
            Action::Stop => self.stopping = true,
            _ => {}
        }
        cx.notify();
        let request = api::call(cx, move |c| async move {
            match action {
                Action::Deploy => application::deploy(&c, &id).await,
                Action::Reload => application::reload(&c, &id, &app_name).await,
                Action::Rebuild => application::redeploy(&c, &id).await,
                Action::Start => application::start(&c, &id).await,
                Action::Stop => application::stop(&c, &id).await,
            }
        });
        let (ok, err) = match action {
            Action::Deploy => ("Application deployed successfully", "Error deploying application"),
            Action::Reload => ("Application reloaded successfully", "Error reloading application"),
            Action::Rebuild => ("Application rebuilt successfully", "Error rebuilding application"),
            Action::Start => ("Application started successfully", "Error starting application"),
            Action::Stop => ("Application stopped successfully", "Error stopping application"),
        };
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.reloading = false;
                this.starting = false;
                this.stopping = false;
                match result {
                    Ok(()) => {
                        sonner::success(ok, None, cx);
                        application_query::refetch(&this.query, cx);
                        if let (Action::Deploy, Route::Service { .. }) = (action, &this.route) {
                            let mut route = this.route.clone();
                            if let Route::Service { tab, .. } = &mut route {
                                *tab = Some("deployments".into());
                            }
                            router::navigate(route, window, cx);
                        }
                    }
                    Err(_) => {
                        sonner::error(err, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn toggle(&mut self, field: &'static str, enabled: bool, cx: &mut Context<Self>) {
        let input = serde_json::json!({ "applicationId": self.application_id, field: enabled });
        let request = api::call(cx, move |c| async move { application::update(&c, &input).await });
        let (ok, err) = if field == "autoDeploy" {
            ("Auto Deploy Updated", "Error updating Auto Deploy")
        } else {
            ("Clean Cache Updated", "Error updating Clean Cache")
        };
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| match result {
                Ok(()) => {
                    sonner::success(ok, None, cx);
                    application_query::refetch(&this.query, cx);
                }
                Err(_) => {
                    sonner::error(err, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Botón con tooltip e `DialogAction` de confirmación.
    #[allow(clippy::too_many_arguments)]
    fn action_button(
        &self,
        action: Action,
        label: &'static str,
        glyph: Lucide,
        variant: Variant,
        loading: bool,
        tooltip: &'static str,
        title: &'static str,
        description: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let weak = cx.entity().downgrade();
        div()
            .id(SharedString::from(format!("action-{label}")))
            .tooltip(move |window, cx| Tooltip::new(tooltip).build(window, cx))
            .child(
                Button::new(SharedString::from(format!("action-button-{label}")))
                    .variant(variant)
                    .loading(loading)
                    .on_click(move |_, window, cx| {
                        let weak = weak.clone();
                        dialog_action::confirm(window, cx, title, description, move |window, cx| {
                            weak.update(cx, |this, cx| this.run(action, window, cx)).ok();
                        });
                    })
                    .child(icon(glyph).mr_1())
                    .child(label),
            )
    }
}

/// `flex flex-row items-center gap-2 justify-between rounded-md px-4 py-2 border`
fn toggle_box(label: &'static str, control: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .px_4()
        .py_2()
        .rounded(radius::md())
        .border_1()
        .border_color(color::border())
        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(label))
        .child(control)
}

impl Render for ShowGeneralApplication {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = session::session(cx).read(cx);
        let can_deploy = s.permissions.can("deployment", "create");
        let can_update = s.permissions.can("service", "create");
        let data = self.query.read(cx).data();
        let status = data.map(|d| d.status().to_string()).unwrap_or_default();
        let running = status == "running";
        let (auto_deploy, clean_cache) = data.map_or((false, false), |d| {
            (d.auto_deploy.unwrap_or(false), d.clean_cache.unwrap_or(false))
        });
        // `<DockerTerminalModal appName serverId serviceId={applicationId}>`
        let terminal = (
            data.map(|d| d.app_name.clone()).unwrap_or_default(),
            data.and_then(|d| d.server_id.clone()),
            self.application_id.clone(),
        );

        let mut buttons: Vec<AnyElement> = Vec::new();
        if can_deploy {
            buttons.push(
                self.action_button(
                    Action::Deploy,
                    "Deploy",
                    Lucide::Rocket,
                    Variant::Default,
                    running,
                    "Downloads the source code and performs a complete build",
                    "Deploy Application",
                    "Are you sure you want to deploy this application?",
                    cx,
                )
                .into_any_element(),
            );
            buttons.push(
                self.action_button(
                    Action::Reload,
                    "Reload",
                    Lucide::RefreshCcw,
                    Variant::Secondary,
                    self.reloading,
                    "Reload the application without rebuilding it",
                    "Reload Application",
                    "Are you sure you want to reload this application?",
                    cx,
                )
                .into_any_element(),
            );
            buttons.push(
                self.action_button(
                    Action::Rebuild,
                    "Rebuild",
                    Lucide::Hammer,
                    Variant::Secondary,
                    running,
                    "Only rebuilds the application without downloading new code",
                    "Rebuild Application",
                    "Are you sure you want to rebuild this application?",
                    cx,
                )
                .into_any_element(),
            );
            buttons.push(if status == "idle" {
                self.action_button(
                    Action::Start,
                    "Start",
                    Lucide::CircleCheck,
                    Variant::Secondary,
                    self.starting,
                    "Start the application (requires a previous successful build)",
                    "Start Application",
                    "Are you sure you want to start this application?",
                    cx,
                )
                .into_any_element()
            } else {
                self.action_button(
                    Action::Stop,
                    "Stop",
                    Lucide::Ban,
                    Variant::Destructive,
                    self.stopping,
                    "Stop the currently running application",
                    "Stop Application",
                    "Are you sure you want to stop this application?",
                    cx,
                )
                .into_any_element()
            });
        }

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                card::card()
                    .bg(color::background())
                    .child(card::card_header().child(div().text_xl().font_weight(FontWeight::MEDIUM).child("Deploy Settings")))
                    .child(
                        card::card_content()
                            .flex()
                            .flex_wrap()
                            .gap_4()
                            .children(buttons)
                            .child(
                                Button::new("open-terminal")
                                    .variant(Variant::Outline)
                                    .on_click(move |_, window, cx| {
                                        let (app_name, server_id, id) = terminal.clone();
                                        docker_terminal_modal::open(app_name, server_id, None, Some(id), window, cx)
                                    })
                                    .child(icon(Lucide::Terminal).mr_1())
                                    .child("Open Terminal"),
                            )
                            .when(can_update, |el| {
                                el.child(toggle_box(
                                    "Autodeploy",
                                    switch::switch(
                                        "toggle-autodeploy",
                                        auto_deploy,
                                        false,
                                        cx.listener(move |this, _, _, cx| this.toggle("autoDeploy", !auto_deploy, cx)),
                                    ),
                                ))
                                .child(toggle_box(
                                    "Clean Cache",
                                    switch::switch(
                                        "toggle-clean-cache",
                                        clean_cache,
                                        false,
                                        cx.listener(move |this, _, _, cx| this.toggle("cleanCache", !clean_cache, cx)),
                                    ),
                                ))
                            }),
                    ),
            )
            .child(self.provider.clone())
            .child(self.build.clone())
    }
}
