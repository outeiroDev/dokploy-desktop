//! `/dashboard/project/$projectId/environment/$environmentId`
//! · `apps/dokploy/src/routes/dashboard/project/$projectId/environment/$environmentId/index.tsx`
//!
//! Servizos do ambiente con estado e despregue. Pendente de portar:
//! `components/dashboard/project/` (add-application, add-compose, add-database,
//! add-template, environment-variables, duplicate-project...).

use std::collections::HashSet;

use dokploy_api::routers::{self, project};
use dokploy_api::schema::{Environment, Project, Service};
use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::shared::breadcrumb_sidebar::{BreadcrumbSidebar, Entry};
use crate::components::shared::status::status_tag;
use crate::router::{self, Route};
use crate::utils::api::{self, Remote};

pub fn page(project_id: &str, environment_id: &str, _: &mut Window, cx: &mut App) -> AnyView {
    let (project_id, environment_id) = (project_id.to_string(), environment_id.to_string());
    cx.new(|cx| EnvironmentPage::new(project_id, environment_id, cx))
        .into()
}

pub struct EnvironmentPage {
    project_id: String,
    environment_id: String,
    data: Remote<(Project, Environment)>,
    deploying: HashSet<String>,
    notice: Option<SharedString>,
    _load: Option<Task<()>>,
}

impl EnvironmentPage {
    fn new(project_id: String, environment_id: String, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            project_id,
            environment_id,
            data: Remote::Loading,
            deploying: HashSet::new(),
            notice: None,
            _load: None,
        };
        this.reload(cx);
        this
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.data = Remote::Loading;
        cx.notify();
        // TODO: usar `project.one` / `environment.one` en vez de filtrar `project.all`.
        let request = api::call(cx, |c| async move { project::all(&c).await });
        let (project_id, environment_id) = (self.project_id.clone(), self.environment_id.clone());
        self._load = Some(cx.spawn(async move |this, cx| {
            let result = request.await.and_then(|projects| {
                let project = projects
                    .into_iter()
                    .find(|p| p.project_id == project_id)
                    .ok_or_else(|| anyhow::anyhow!("proxecto {project_id} non atopado"))?;
                let env = project
                    .environments
                    .iter()
                    .find(|e| e.environment_id == environment_id)
                    .cloned()
                    .ok_or_else(|| anyhow::anyhow!("ambiente {environment_id} non atopado"))?;
                Ok((project, env))
            });
            this.update(cx, |this, cx| {
                this.data = result.into();
                cx.notify();
            })
            .ok();
        }));
    }

    fn deploy(&mut self, service: Service, cx: &mut Context<Self>) {
        if !self.deploying.insert(service.id.clone()) {
            return;
        }
        cx.notify();
        let (kind, id) = (service.kind, service.id.clone());
        let request = api::call(cx, move |c| async move { routers::deploy(&c, kind, &id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.deploying.remove(&service.id);
                this.notice = Some(match result {
                    Ok(()) => format!("Despregue de «{}» encolado", service.name).into(),
                    Err(err) => format!("Erro despregando «{}»: {err:#}", service.name).into(),
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl EnvironmentPage {
    fn body(&mut self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let (project, env) = match &self.data {
            Remote::Loading => return div().p_6().text_color(muted).child("Cargando…"),
            Remote::Failed(err) => return div().p_6().text_color(cx.theme().danger).child(err.clone()),
            Remote::Ready(data) => data,
        };

        let rows = env
            .services
            .iter()
            .enumerate()
            .map(|(i, service)| {
                let deploying = self.deploying.contains(&service.id);
                let svc = service.clone();
                let route = Route::Service {
                    project_id: self.project_id.clone(),
                    environment_id: self.environment_id.clone(),
                    kind: service.kind,
                    service_id: service.id.clone(),
                    tab: None,
                };
                div()
                    .id(("service", i))
                    .h_flex()
                    .gap_3()
                    .px_6()
                    .py_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .cursor_pointer()
                    .hover(|s| s.bg(cx.theme().secondary))
                    .on_click(move |_, window, cx| router::navigate(route.clone(), window, cx))
                    .child(div().flex_1().child(service.name.clone()))
                    .child(Tag::secondary().small().child(service.kind.label()))
                    .child(status_tag(service.status))
                    .child(
                        Button::new(("deploy", i))
                            .small()
                            .ghost()
                            .icon(IconName::RefreshCw)
                            .label("Deploy")
                            .loading(deploying)
                            .disabled(deploying)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.deploy(svc.clone(), cx)
                            })),
                    )
            })
            .collect::<Vec<_>>();

        div()
            .v_flex()
            .size_full()
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .px_6()
                    .pt_5()
                    .pb_3()
                    .child(div().text_xl().font_semibold().child(project.name.clone()))
                    .child(div().text_color(muted).child(format!("/ {}", env.name)))
                    .child(div().flex_1())
                    .child(
                        Button::new("refresh")
                            .small()
                            .ghost()
                            .icon(IconName::RefreshCw)
                            .on_click(cx.listener(|this, _, _, cx| this.reload(cx))),
                    ),
            )
            .when_some(self.notice.clone(), |el, notice| {
                el.child(div().px_6().pb_2().text_sm().text_color(muted).child(notice))
            })
            .child(
                div()
                    .id("services")
                    .flex_1()
                    .overflow_y_scroll()
                    .children(rows)
                    .when(env.services.is_empty(), |el| {
                        el.child(div().px_6().text_color(muted).child("Sen servizos neste ambiente"))
                    }),
            )
    }
}

impl Render for EnvironmentPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Provisional: Dokploy usa `AdvanceBreadcrumb` (selectores de proxecto/ambiente/servizo).
        let mut list = vec![Entry::link("Projects", Route::Projects)];
        if let Remote::Ready((project, env)) = &self.data {
            list.push(Entry::page(project.name.clone()));
            let others = project
                .environments
                .iter()
                .map(|e| {
                    (
                        SharedString::from(e.name.clone()),
                        Route::Environment {
                            project_id: project.project_id.clone(),
                            environment_id: e.environment_id.clone(),
                        },
                    )
                })
                .collect();
            list.push(Entry::dropdown(env.name.clone(), others));
        }
        div()
            .flex()
            .flex_col()
            .w_full()
            .child(BreadcrumbSidebar::new(list))
            .child(self.body(cx))
    }
}
