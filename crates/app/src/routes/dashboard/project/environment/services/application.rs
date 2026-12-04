//! `/dashboard/project/$projectId/environment/$environmentId/services/application/$applicationId`
//! · `apps/dokploy/src/routes/dashboard/project/$projectId/environment/$environmentId/services/application/$applicationId.tsx`
//!
//! Cabeceira (icona, estado, nome, servidor, editar/transferir/borrar) e as pestanas
//! (`?tab=`), cada unha montada a primeira vez que se abre coa súa `tab(...)`.
//! Pendente: `AdvanceBreadcrumb` (migas provisionais) e `UseKeyboardNav`.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use dokploy_api::routers::settings;
use dokploy_api::schema::ServiceKind;
use dokploy_api::schema::application::Application;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::application_query::{self, ApplicationQuery};
use crate::components::dashboard::application::icon::show_icon_settings;
use crate::components::dashboard::application::{
    deployments, environment, general, logs, preview_deployments, update_application,
};
use crate::components::dashboard::compose::delete_service;
use crate::components::dashboard::shared::transfer_service::{self, Transfer};
use crate::components::shared::breadcrumb_sidebar::{BreadcrumbSidebar, Entry};
use crate::components::shared::placeholder::Placeholder;
use crate::components::shared::status_tooltip::status_tooltip;
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, sonner, tabs};
use crate::globals::{color, radius};
use crate::router::{self, Route, Settings};
use crate::utils::{Callback, api, session};

pub fn page(route: Route, window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| ApplicationPage::new(route, window, cx)).into()
}

/// `TabsTrigger`s de Dokploy, na mesma orde.
const TABS: &[(&str, &str)] = &[
    ("general", "General"),
    ("environment", "Environment"),
    ("domains", "Domains"),
    ("deployments", "Deployments"),
    ("preview-deployments", "Preview Deployments"),
    ("schedules", "Schedules"),
    ("volume-backups", "Volume Backups"),
    ("logs", "Logs"),
    ("patches", "Patches"),
    ("monitoring", "Monitoring"),
    ("advanced", "Advanced"),
];

pub struct ApplicationPage {
    route: Route,
    application_id: String,
    project_id: String,
    environment_id: String,
    query: Entity<ApplicationQuery>,
    tab: &'static str,
    views: HashMap<&'static str, AnyView>,
    /// `api.settings.getIp`
    server_ip: Option<String>,
    /// Icona decodificada (`data?.icon`), recalculada só se cambia.
    icon: Option<(String, Option<Arc<Image>>)>,
    transfer: Entity<Transfer>,
    _subs: Vec<Subscription>,
}

impl ApplicationPage {
    fn new(route: Route, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let Route::Service {
            project_id,
            environment_id,
            service_id,
            tab,
            ..
        } = &route
        else {
            unreachable!("a páxina da aplicación só se monta en rutas de servizo")
        };
        let query = application_query::get(service_id, cx);
        let transfer = cx.new(|_| Transfer::new());
        let session = session::session(cx);
        let ip = api::call(cx, |c| async move { settings::get_ip(&c).await });
        cx.spawn(async move |this, cx| {
            if let Ok(ip) = ip.await {
                this.update(cx, |this, cx| {
                    this.server_ip = ip;
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
        let tab = TABS
            .iter()
            .find(|(v, _)| Some(*v) == tab.as_deref())
            .map_or("general", |(v, _)| *v);
        Self {
            application_id: service_id.clone(),
            project_id: project_id.clone(),
            environment_id: environment_id.clone(),
            route: route.clone(),
            _subs: vec![
                cx.observe(&query, |_, _, cx| cx.notify()),
                cx.observe(&session, |_, _, cx| cx.notify()),
                cx.observe(&transfer, |_, _, cx| cx.notify()),
            ],
            query,
            tab,
            views: HashMap::new(),
            server_ip: None,
            icon: None,
            transfer,
        }
    }

    fn refetch(&self) -> Callback {
        let query = self.query.clone();
        Rc::new(move |_, cx| application_query::refetch(&query, cx))
    }

    /// Pestanas visibles segundo permisos e datos (as condicións do `<TabsList>`).
    fn visible_tabs(&self, data: Option<&Application>, cx: &App) -> Vec<(&'static str, &'static str)> {
        let s = session::session(cx).read(cx);
        let can = |r: &str, a: &str| s.permissions.can(r, a);
        let is_cloud = s.is_cloud;
        TABS.iter()
            .copied()
            .filter(|(value, _)| match *value {
                "environment" => can("envVars", "read"),
                "domains" => can("domain", "read"),
                "deployments" | "preview-deployments" => can("deployment", "read"),
                "schedules" => can("schedule", "read"),
                "volume-backups" => can("volumeBackup", "read"),
                "logs" => can("logs", "read"),
                "patches" => data.is_none_or(|d| d.source_type() != "docker"),
                "monitoring" => {
                    can("monitoring", "read")
                        && data.is_none_or(|d| (d.server_id.is_some() && is_cloud) || d.server.is_none())
                }
                "advanced" => can("service", "create"),
                _ => true,
            })
            .collect()
    }

    /// Monta (unha vez) a vista da pestana.
    fn tab_view(&mut self, value: &'static str, window: &mut Window, cx: &mut Context<Self>) -> AnyView {
        if let Some(view) = self.views.get(value) {
            return view.clone();
        }
        let route = match &self.route {
            Route::Service {
                project_id,
                environment_id,
                kind,
                service_id,
                ..
            } => Route::Service {
                project_id: project_id.clone(),
                environment_id: environment_id.clone(),
                kind: *kind,
                service_id: service_id.clone(),
                tab: Some(value.to_string()),
            },
            other => other.clone(),
        };
        let view = match value {
            "general" => general::tab(&route, window, cx),
            "environment" => environment::tab(&route, window, cx),
            "deployments" => deployments::tab(&route, window, cx),
            "preview-deployments" => preview_deployments::tab(&route, window, cx),
            "logs" => logs::tab(&route, window, cx),
            // Pestanas doutros axentes: `components::dashboard::application::<x>::tab`.
            "domains" => Placeholder::view(route, &["dashboard/application/domains"], cx),
            "schedules" => Placeholder::view(route, &["dashboard/application/schedules"], cx),
            "volume-backups" => Placeholder::view(route, &["dashboard/application/volume-backups"], cx),
            "monitoring" => Placeholder::view(
                route,
                &["dashboard/monitoring/free/container", "dashboard/monitoring/paid/container"],
                cx,
            ),
            "patches" => Placeholder::view(route, &["dashboard/application/patches"], cx),
            _ => Placeholder::view(route, &["dashboard/application/advanced"], cx),
        };
        self.views.insert(value, view.clone());
        view
    }

    fn icon_image(&mut self, data: &Application) -> Option<Arc<Image>> {
        let url = data.icon.clone().unwrap_or_default();
        if self.icon.as_ref().map(|(u, _)| u) != Some(&url) {
            let image = show_icon_settings::image_from_data_url(&url);
            self.icon = Some((url, image));
        }
        self.icon.as_ref().and_then(|(_, i)| i.clone())
    }

    fn header(&mut self, data: &Application, cx: &mut Context<Self>) -> Div {
        let s = session::session(cx).read(cx);
        let can_create = s.permissions.can("service", "create");
        let can_delete = s.permissions.can("service", "delete");
        let inactive = data.server.as_ref().and_then(|s| s.server_status.as_deref()) == Some("inactive");
        let server_ok = data.server_id.is_none()
            || data.server.as_ref().and_then(|s| s.server_status.as_deref()) == Some("active");
        let ip = data
            .server
            .as_ref()
            .and_then(|s| s.ip_address.clone())
            .or_else(|| self.server_ip.clone());
        let server_name = data
            .server
            .as_ref()
            .map(|s| s.name.clone())
            .unwrap_or_else(|| "Dokploy Server".into());
        let image = self.icon_image(data);
        let has_icon = image.is_some();
        let (id, refetch) = (self.application_id.clone(), self.refetch());
        let transferring = self.transfer.read(cx).transferring;

        let title = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .text_xl()
                    .font_weight(FontWeight::MEDIUM)
                    .child(
                        div()
                            .relative()
                            .flex()
                            .items_center()
                            .gap_4()
                            .child(show_icon_settings::trigger("service-icon", image, ServiceKind::Application, {
                                let (id, refetch) = (id.clone(), refetch.clone());
                                move |_, window, cx| {
                                    show_icon_settings::open(
                                        id.clone(),
                                        ServiceKind::Application,
                                        has_icon,
                                        refetch.clone(),
                                        window,
                                        cx,
                                    )
                                }
                            }))
                            .child(div().absolute().right(px(-4.)).top(px(-8.)).child(status_tooltip(
                                "app-status",
                                data.application_status.as_deref(),
                                px(14.),
                            ))),
                    )
                    .child(div().min_w_0().truncate().child(data.name.clone())),
            )
            .when_some(data.description.clone().filter(|d| !d.is_empty()), |el, d| {
                el.child(card::description(d))
            })
            .child(
                div()
                    .text_sm()
                    .text_color(color::muted_foreground())
                    .min_w_0()
                    .truncate()
                    .child(data.app_name.clone()),
            );

        let server = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .id("server-badge")
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        if let Some(ip) = ip.clone() {
                            cx.write_to_clipboard(ClipboardItem::new_string(ip));
                            sonner::success("IP Address Copied!", None, cx);
                        }
                    })
                    .child(badge(
                        if server_ok { BadgeVariant::Default } else { BadgeVariant::Destructive },
                        server_name,
                    )),
            )
            .when(inactive, |el| {
                el.child(
                    div()
                        .id("server-inactive-help")
                        .child(icon(Lucide::CircleQuestionMark).text_color(color::muted_foreground()))
                        .tooltip(|window, cx| {
                            Tooltip::new(
                                "You cannot, deploy this application because the server is inactive, please upgrade your plan to add more servers.",
                            )
                            .build(window, cx)
                        }),
                )
            });

        let actions = div()
            .flex()
            .gap_2()
            .justify_end()
            .when(can_create, |el| {
                let (id, refetch) = (id.clone(), refetch.clone());
                let (name, description) = (data.name.clone(), data.description.clone().unwrap_or_default());
                el.child(update_application::trigger(move |_, window, cx| {
                    update_application::open(
                        id.clone(),
                        name.clone(),
                        description.clone(),
                        refetch.clone(),
                        window,
                        cx,
                    )
                }))
            })
            .when(can_create, |el| {
                let (id, refetch, transfer) = (id.clone(), refetch.clone(), self.transfer.clone());
                let server_id = data.server_id.clone();
                el.child(transfer_service::trigger(transferring, move |_, window, cx| {
                    transfer_service::open(
                        ServiceKind::Application,
                        id.clone(),
                        server_id.clone(),
                        transfer.clone(),
                        refetch.clone(),
                        window,
                        cx,
                    )
                }))
            })
            .when(can_delete, |el| {
                let target = (
                    id.clone(),
                    data.name.clone(),
                    data.app_name.clone(),
                    data.status() == "running",
                    self.project_id.clone(),
                    self.environment_id.clone(),
                );
                el.child(delete_service::trigger(move |_, window, cx| {
                    let (id, name, app_name, running, project_id, environment_id) = target.clone();
                    delete_service::open(
                        delete_service::Target {
                            kind: ServiceKind::Application,
                            id,
                            name,
                            app_name,
                            running,
                            project_id,
                            environment_id,
                        },
                        window,
                        cx,
                    )
                }))
            });

        // `CardHeader`: `flex-row justify-between items-center p-6 gap-1.5`
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_1p5()
            .p_6()
            .child(title)
            .child(div().flex().flex_col().gap_2().child(server).child(actions))
    }

    fn content(&mut self, data: &Application, window: &mut Window, cx: &mut Context<Self>) -> Div {
        // `CardContent`: `space-y-2 px-6 py-8 border-t`
        let content = div().flex().flex_col().gap_2().px_6().py_8().border_t_1().border_color(color::border());
        if let Some(server) = data.server.as_ref().filter(|s| s.server_status.as_deref() == Some("inactive")) {
            return content.child(
                div()
                    .flex()
                    .h(px(480.))
                    .border_2()
                    .border_dashed()
                    .border_color(color::border())
                    .rounded(radius::xl())
                    .p_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap_3()
                            .m_auto()
                            .max_w(px(768.))
                            .text_base()
                            .text_color(color::muted_foreground())
                            .child(icon(Lucide::ServerOff).size_10())
                            .child(div().text_center().child(format!(
                                "This service is hosted on the server {}, but this server has been disabled because your current plan doesn't include enough servers. Please purchase more servers to regain access to this application.",
                                server.name
                            )))
                            .child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .child("Go to")
                                    .child(
                                        div()
                                            .id("billing-link")
                                            .cursor_pointer()
                                            .text_color(color::primary())
                                            .on_click(|_, window, cx| {
                                                router::navigate(Route::Settings(Settings::Billing), window, cx)
                                            })
                                            .child("Billing"),
                                    ),
                            ),
                    ),
            );
        }

        let visible = self.visible_tabs(Some(data), cx);
        if !visible.iter().any(|(v, _)| *v == self.tab) {
            self.tab = "general";
        }
        let current = self.tab;
        let triggers = visible.iter().map(|(value, title)| {
            let value: &'static str = value;
            tabs::trigger(
                SharedString::from(format!("app-tab-{value}")),
                *title,
                value == current,
                cx.listener(move |this, _, _, cx| {
                    this.tab = value;
                    cx.notify();
                }),
            )
            .flex_none()
        })
        .collect::<Vec<_>>();
        let view = self.tab_view(current, window, cx);
        content
            .child(
                div()
                    .id("app-tabs")
                    .flex()
                    .w_full()
                    .overflow_x_scroll()
                    .child(tabs::list().gap_8().justify_start().children(triggers)),
            )
            .child(div().pt_2p5().child(view))
    }
}

impl Render for ApplicationPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let data = self.query.read(cx).data().cloned();
        let error = self.query.read(cx).error().cloned();

        // Provisional: Dokploy usa `AdvanceBreadcrumb`.
        let mut crumbs = vec![Entry::link("Projects", Route::Projects)];
        if let Some(env) = data.as_ref().and_then(|d| d.environment.as_ref()) {
            if let Some(project) = &env.project {
                crumbs.push(Entry::page(project.name.clone()));
            }
            crumbs.push(Entry::link(
                env.name.clone(),
                Route::Environment {
                    project_id: self.project_id.clone(),
                    environment_id: self.environment_id.clone(),
                },
            ));
        }
        crumbs.push(Entry::page(data.as_ref().map_or_else(|| "Application".to_string(), |d| d.name.clone())));

        let body = match &data {
            Some(data) => {
                let header = self.header(data, cx);
                let content = self.content(data, window, cx);
                div().flex().flex_col().child(header).child(content)
            }
            None => div().p_6().text_sm().text_color(color::muted_foreground()).child(match error {
                Some(err) => div().text_color(color::destructive()).child(err),
                None => div().child("Loading..."),
            }),
        };

        div()
            .flex()
            .flex_col()
            .w_full()
            .pb_10()
            .child(BreadcrumbSidebar::new(crumbs))
            .child(card::page_shell(body).w_full())
    }
}
