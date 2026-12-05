//! ≈ `components/dashboard/compose/general/actions.tsx`: Deploy, Rebuild, Start/Stop,
//! "Open Terminal" e o interruptor Autodeploy.

use dokploy_api::routers::compose;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::compose::compose_query::{self, ComposeQuery};
use crate::components::dashboard::settings::web_server::docker_terminal_modal;
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{sonner, switch};
use crate::globals::{color, radius};
use crate::router::{self, Route};
use crate::utils::{api, session};

#[derive(Clone, Copy)]
enum Action {
    Deploy,
    Rebuild,
    Start,
    Stop,
}

pub struct ComposeActions {
    route: Route,
    compose_id: String,
    query: Entity<ComposeQuery>,
    starting: bool,
    stopping: bool,
    _subs: Vec<Subscription>,
}

impl ComposeActions {
    pub fn new(route: Route, compose_id: String, cx: &mut Context<Self>) -> Self {
        let query = compose_query::get(&compose_id, cx);
        Self {
            _subs: vec![
                cx.observe(&query, |_, _, cx| cx.notify()),
                cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
            ],
            route,
            compose_id,
            query,
            starting: false,
            stopping: false,
        }
    }

    fn run(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.compose_id.clone();
        match action {
            Action::Start => self.starting = true,
            Action::Stop => self.stopping = true,
            _ => {}
        }
        cx.notify();
        let request = api::call(cx, move |c| async move {
            match action {
                Action::Deploy => compose::deploy(&c, &id).await,
                Action::Rebuild => compose::redeploy(&c, &id).await,
                Action::Start => compose::start(&c, &id).await,
                Action::Stop => compose::stop(&c, &id).await,
            }
        });
        let (ok, err) = match action {
            Action::Deploy => ("Compose deployed successfully", "Error deploying compose"),
            Action::Rebuild => ("Compose rebuilt successfully", "Error rebuilding compose"),
            Action::Start => ("Compose started successfully", "Error starting compose"),
            Action::Stop => ("Compose stopped successfully", "Error stopping compose"),
        };
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.starting = false;
                this.stopping = false;
                match result {
                    Ok(()) => {
                        sonner::success(ok, None, cx);
                        compose_query::refetch(&this.query, cx);
                        if let Action::Deploy = action {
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

    fn toggle_auto_deploy(&mut self, enabled: bool, cx: &mut Context<Self>) {
        let input = serde_json::json!({ "composeId": self.compose_id, "autoDeploy": enabled });
        let request = api::call(cx, move |c| async move { compose::update(&c, &input).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| match result {
                Ok(()) => {
                    sonner::success("Auto Deploy Updated", None, cx);
                    compose_query::refetch(&this.query, cx);
                }
                Err(_) => {
                    sonner::error("Error updating Auto Deploy", cx);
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
    ) -> AnyElement {
        let weak = cx.entity().downgrade();
        div()
            .id(SharedString::from(format!("compose-action-{label}")))
            .tooltip(move |window, cx| Tooltip::new(tooltip).build(window, cx))
            .child(
                Button::new(SharedString::from(format!("compose-action-button-{label}")))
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
            .into_any_element()
    }
}

impl Render for ComposeActions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = session::session(cx).read(cx);
        let can_deploy = s.permissions.can("deployment", "create");
        let can_update = s.permissions.can("service", "create");
        let data = self.query.read(cx).data();
        let running = data.is_some_and(|d| d.compose_status.as_deref() == Some("running"));
        // `data?.composeType === "docker-compose" && data?.composeStatus === "idle"`
        let can_start = data.is_some_and(|d| {
            d.compose_type.as_deref() == Some("docker-compose") && d.compose_status.as_deref() == Some("idle")
        });
        let auto_deploy = data.and_then(|d| d.auto_deploy).unwrap_or(false);
        // `<DockerTerminalModal appName serverId appType={composeType || "docker-compose"} serviceId>`
        let terminal = data.map(|d| {
            (
                d.app_name.clone(),
                d.server_id.clone(),
                d.compose_type.clone().unwrap_or_else(|| "docker-compose".into()),
                d.compose_id.clone(),
            )
        });

        let mut buttons: Vec<AnyElement> = Vec::new();
        if can_deploy {
            buttons.push(self.action_button(
                Action::Deploy,
                "Deploy",
                Lucide::Rocket,
                Variant::Default,
                running,
                "Downloads the source code and performs a complete build",
                "Deploy Compose",
                "Are you sure you want to deploy this compose?",
                cx,
            ));
            buttons.push(self.action_button(
                Action::Rebuild,
                "Rebuild",
                Lucide::RefreshCcw,
                Variant::Secondary,
                running,
                "Rebuilds the compose without downloading the source code",
                "Rebuild Compose",
                "Are you sure you want to rebuild this compose?",
                cx,
            ));
            buttons.push(if can_start {
                self.action_button(
                    Action::Start,
                    "Start",
                    Lucide::CircleCheck,
                    Variant::Secondary,
                    self.starting,
                    "Start the compose (requires a previous successful build)",
                    "Start Compose",
                    "Are you sure you want to start this compose?",
                    cx,
                )
            } else {
                self.action_button(
                    Action::Stop,
                    "Stop",
                    Lucide::Ban,
                    Variant::Destructive,
                    self.stopping,
                    "Stop the currently running compose",
                    "Stop Compose",
                    "Are you sure you want to stop this compose?",
                    cx,
                )
            });
        }

        // `flex flex-row gap-4 w-full flex-wrap`
        div()
            .flex()
            .flex_wrap()
            .w_full()
            .gap_4()
            .children(buttons)
            .child(
                Button::new("compose-open-terminal")
                    .variant(Variant::Outline)
                    .on_click(move |_, window, cx| {
                        let (app_name, server_id, app_type, id) = terminal.clone().unwrap_or_default();
                        docker_terminal_modal::open(app_name, server_id, Some(app_type), Some(id), window, cx)
                    })
                    .child(icon(Lucide::Terminal).mr_1())
                    .child("Open Terminal"),
            )
            .when(can_update, |el| {
                // `flex flex-row items-center gap-2 rounded-md px-4 py-2 border`
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_4()
                        .py_2()
                        .rounded(radius::md())
                        .border_1()
                        .border_color(color::border())
                        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child("Autodeploy"))
                        .child(switch::switch(
                            "compose-toggle-autodeploy",
                            auto_deploy,
                            false,
                            cx.listener(move |this, _, _, cx| this.toggle_auto_deploy(!auto_deploy, cx)),
                        )),
                )
            })
    }
}
