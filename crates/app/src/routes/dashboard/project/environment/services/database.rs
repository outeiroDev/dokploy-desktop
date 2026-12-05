//! Páxina común das seis rutas de bases de datos
//! (`.../services/{postgres,mysql,mariadb,mongo,redis,libsql}/$<db>Id.tsx`): en Dokploy son
//! seis copias que só cambian no tipo, na icona, en que redis non ten Backups e en que
//! libsql non comproba permisos (usa o `auth` antigo).
//!
//! Cabeceira (icona co estado, nome, descrición, `appName`, servidor, Update/Transfer/Delete)
//! e as pestanas de `?tab=`. Environment, Logs e Monitoring pórtaas outra feature: deixan un
//! aviso co `tab(...)` que hai que chamar.

use std::collections::HashMap;
use std::rc::Rc;

use dokploy_api::schema::ServiceKind;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::shared::database::DatabaseStore;
use crate::components::dashboard::compose::delete_service;
use crate::components::dashboard::shared::transfer_service::TransferService;
use crate::components::dashboard::shared::update_database;
use crate::components::dashboard::{
    database, libsql, mariadb, mongo, mysql, postgres, redis, shared,
};
use crate::components::icons::data_tools_icons::db_engine_icon;
use crate::components::shared::advance_breadcrumb::{self, AdvanceBreadcrumb};
use crate::components::shared::placeholder::pending_from;
use crate::components::shared::status_tooltip::status_tooltip;
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, sonner, tabs};
use crate::globals::{color, radius};
use crate::router::{self, Route, Settings};
use crate::utils::session;

pub fn page(route: Route, window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| DatabasePage::new(route, window, cx)).into()
}

pub struct DatabasePage {
    route: Route,
    /// `AdvanceBreadcrumb`: proxecto / ambiente / servizo con selectores.
    breadcrumb: Entity<AdvanceBreadcrumb>,
    kind: ServiceKind,
    id: String,
    project_id: String,
    environment_id: String,
    store: Entity<DatabaseStore>,
    transfer: Entity<TransferService>,
    /// `const { tab = "general" } = Route.useSearch()`
    tab: String,
    /// Vistas xa montadas de cada pestana (conservan o estado ao cambiar).
    views: HashMap<&'static str, AnyView>,
    _subs: Vec<Subscription>,
}

impl DatabasePage {
    fn new(route: Route, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let breadcrumb = advance_breadcrumb::view(&route, window, cx);
        let Route::Service {
            project_id,
            environment_id,
            kind,
            service_id,
            tab,
        } = route.clone()
        else {
            unreachable!("DatabasePage só se usa en rutas de servizo")
        };
        let store = DatabaseStore::get(kind, &service_id, cx);
        let weak = store.downgrade();
        let transfer = cx.new(|cx| {
            TransferService::new(
                kind,
                service_id.clone(),
                None,
                Rc::new(move |cx| crate::components::dashboard::shared::database::reload_store(&weak, cx)),
                cx,
            )
        });
        let subs = vec![
            cx.observe_in(&store, window, |this, store, window, cx| {
                let (failed, server_id) = {
                    let s = store.read(cx);
                    (s.failed, s.data.as_ref().and_then(|d| d.server_id.clone()))
                };
                this.transfer.update(cx, |t, _| t.set_server_id(server_id));
                // `.catch(() => null)` → `redirect({ to: "/dashboard/home" })`
                if failed {
                    router::navigate(Route::Home, window, cx);
                }
                cx.notify();
            }),
            cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
        ];
        Self {
            breadcrumb,
            route,
            kind,
            id: service_id,
            project_id,
            environment_id,
            store,
            transfer,
            tab: tab.unwrap_or_else(|| "general".into()),
            views: HashMap::new(),
            _subs: subs,
        }
    }

    /// Os `TabsTrigger` visibles (`value`, título), coas mesmas condicións que Dokploy.
    fn tabs(&self, cx: &App) -> Vec<(&'static str, &'static str)> {
        let session = session::session(cx).read(cx);
        let legacy = self.kind == ServiceKind::Libsql;
        let can = |resource: &str, action: &str| legacy || session.permissions.can(resource, action);
        let (server_id, has_server) = self
            .store
            .read(cx)
            .data
            .as_ref()
            .map_or((false, false), |d| (d.server_id.is_some(), d.server.is_some()));
        let mut tabs = vec![("general", "General")];
        if can("envVars", "read") {
            tabs.push(("environment", "Environment"));
        }
        if can("logs", "read") {
            tabs.push(("logs", "Logs"));
        }
        if can("monitoring", "read") && ((server_id && session.is_cloud) || !has_server) {
            tabs.push(("monitoring", "Monitoring"));
        }
        if self.kind != ServiceKind::Redis {
            tabs.push(("backups", "Backups"));
        }
        if can("service", "create") {
            tabs.push(("advanced", "Advanced"));
        }
        tabs
    }

    /// Monta (ou reutiliza) a vista dunha pestana.
    fn view(&mut self, value: &'static str, window: &mut Window, cx: &mut Context<Self>) -> AnyView {
        if let Some(view) = self.views.get(value) {
            return view.clone();
        }
        let route = &self.route;
        let view = match value {
            "general" => match self.kind {
                ServiceKind::Postgres => postgres::general::tab(route, window, cx),
                ServiceKind::Mysql => mysql::general::tab(route, window, cx),
                ServiceKind::Mariadb => mariadb::general::tab(route, window, cx),
                ServiceKind::Mongo => mongo::general::tab(route, window, cx),
                ServiceKind::Redis => redis::general::tab(route, window, cx),
                _ => libsql::general::tab(route, window, cx),
            },
            "backups" => database::backups::tab(route, window, cx),
            "advanced" => shared::tab(route, window, cx),
            "environment" => crate::components::dashboard::application::environment::tab(route, window, cx),
            "logs" => crate::components::dashboard::application::logs::tab(route, window, cx),
            "monitoring" => crate::components::dashboard::monitoring::tab(route, window, cx),
            _ => pending_tab(&[], cx),
        };
        self.views.insert(value, view.clone());
        view
    }

    fn header(&self, cx: &mut Context<Self>) -> Div {
        let store = self.store.read(cx);
        let data = store.data.clone().unwrap_or_default();
        let ip = store.ip();
        let session = session::session(cx).read(cx);
        let legacy = self.kind == ServiceKind::Libsql;
        let owner = session.auth.as_ref().is_some_and(|a| a.role == "owner");
        let can_create = session.permissions.can("service", "create");
        let can_delete = session.permissions.can("service", "delete");
        let (show_update, show_transfer, show_delete) = if legacy {
            (true, owner || can_create, owner || can_delete)
        } else {
            (can_create, can_create, can_delete)
        };
        let inactive = data.server.as_ref().and_then(|s| s.server_status.as_deref()) == Some("inactive");
        let server_variant = match (&data.server_id, data.server.as_ref().and_then(|s| s.server_status.as_deref())) {
            (None, _) | (_, Some("active")) => BadgeVariant::Default,
            _ => BadgeVariant::Destructive,
        };
        let server_name = data.server.as_ref().map_or_else(|| "Dokploy Server".to_string(), |s| s.name.clone());

        let title = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .min_w_0()
                    .gap_2()
                    .text_xl()
                    .font_weight(FontWeight::MEDIUM)
                    .child(
                        div()
                            .relative()
                            .flex()
                            .flex_row()
                            .gap_4()
                            .children(db_engine_icon(self.kind.router(), px(24.)))
                            .child(div().absolute().right(px(-4.)).top(px(-8.)).child(status_tooltip(
                                "db-status",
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
                    .min_w_0()
                    .truncate()
                    .text_color(color::muted_foreground())
                    .child(data.app_name.clone()),
            );

        let server = div()
            .flex()
            .flex_row()
            .max_w_full()
            .min_w_0()
            .gap_2()
            .child(
                div()
                    .id("server-badge")
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        if !ip.is_empty() {
                            cx.write_to_clipboard(ClipboardItem::new_string(ip.clone()));
                            sonner::success("IP Address Copied!", None, cx);
                        }
                    })
                    .child(badge(server_variant, server_name)),
            )
            .when(inactive, |el| {
                el.child(
                    div()
                        .id("server-inactive-help")
                        .flex()
                        .items_center()
                        .tooltip(|window, cx| {
                            Tooltip::new(
                                "You cannot, deploy this application because the server is inactive, please upgrade your plan to add more servers.",
                            )
                            .build(window, cx)
                        })
                        .child(icon(Lucide::CircleQuestionMark).text_color(color::muted_foreground())),
                )
            });

        let actions = div()
            .flex()
            .flex_row()
            .gap_2()
            .justify_end()
            .when(show_update, |el| el.child(update_database::trigger(self.kind, self.id.clone())))
            .when(show_transfer, |el| el.child(self.transfer.clone()))
            .when(show_delete, |el| {
                let (kind, id) = (self.kind, self.id.clone());
                let (project_id, environment_id) = (self.project_id.clone(), self.environment_id.clone());
                let (name, app_name) = (data.name.clone(), data.app_name.clone());
                let running = data.application_status.as_deref() == Some("running");
                el.child(delete_service::trigger(move |_, window, cx| {
                    delete_service::open(
                        delete_service::Target {
                            kind,
                            id: id.clone(),
                            name: name.clone(),
                            app_name: app_name.clone(),
                            running,
                            project_id: project_id.clone(),
                            environment_id: environment_id.clone(),
                        },
                        window,
                        cx,
                    )
                }))
            });

        // `CardHeader`: `flex md:flex-row md:justify-between md:items-center p-6 gap-1.5`
        div()
            .flex()
            .flex_row()
            .w_full()
            .min_w_0()
            .items_center()
            .justify_between()
            .gap_1p5()
            .p_6()
            .child(title)
            .child(div().flex().flex_col().gap_2().min_w_0().child(server).child(actions))
    }

    fn body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let data = self.store.read(cx).data.clone().unwrap_or_default();
        if let Some(server) = data.server.as_ref().filter(|s| s.server_status.as_deref() == Some("inactive")) {
            return div()
                .flex()
                .h(window.viewport_size().height * 0.55)
                .border_2()
                .border_dashed()
                .border_color(color::border())
                .rounded(radius::xl())
                .p_4()
                .child(
                    div()
                        .max_w(px(768.))
                        .mx_auto()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_3()
                        .child(icon(Lucide::ServerOff).size_10().text_color(color::muted_foreground()))
                        .child(
                            div().text_center().text_base().text_color(color::muted_foreground()).child(format!(
                                "This service is hosted on the server {}, but this server has been disabled because your current plan doesn't include enough servers. Please purchase more servers to regain access to this application.",
                                server.name
                            )),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_1()
                                .text_base()
                                .text_color(color::muted_foreground())
                                .child("Go to")
                                .child(
                                    div()
                                        .id("billing-link")
                                        .text_color(color::primary())
                                        .cursor_pointer()
                                        .on_click(|_, window, cx| {
                                            router::navigate(Route::Settings(Settings::Billing), window, cx)
                                        })
                                        .child("Billing"),
                                ),
                        ),
                )
                .into_any_element();
        }

        let tabs = self.tabs(cx);
        let current = tabs.iter().find(|(v, _)| *v == self.tab).map(|(v, _)| *v);
        let list = tabs::list().children(tabs.iter().map(|(value, title)| {
            let value = *value;
            tabs::trigger(SharedString::from(format!("db-tab-{value}")), *title, Some(value) == current, cx.listener(
                move |this, _, _, cx| {
                    this.tab = value.to_string();
                    cx.notify();
                },
            ))
        }));
        let content = current.map(|value| self.view(value, window, cx));
        div()
            .flex()
            .flex_col()
            .w_full()
            .gap_2()
            .child(div().flex().flex_row().items_center().justify_between().w_full().gap_4().child(list))
            .children(content)
            .into_any_element()
    }
}

/// Pestana doutra feature aínda sen portar.
fn pending_tab(from: &'static [&'static str], cx: &mut App) -> AnyView {
    cx.new(|_| PendingTab { from }).into()
}

struct PendingTab {
    from: &'static [&'static str],
}

impl Render for PendingTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().pt_2p5().child(
            div()
                .flex()
                .flex_col()
                .gap_4()
                .border_1()
                .border_color(color::border())
                .rounded(radius::lg())
                .p_6()
                .child(pending_from(self.from, cx)),
        )
    }
}

impl Render for DatabasePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let header = self.header(cx);
        let body = self.body(window, cx);
        div()
            .flex()
            .flex_col()
            .w_full()
            .child(self.breadcrumb.clone())
            .child(
                div().pb_10().child(
                    card::sidebar_card().h_full().child(
                        card::inner()
                            .child(header)
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .px_6()
                                    .py_8()
                                    .border_t_1()
                                    .border_color(color::border())
                                    .child(body),
                            ),
                    ),
                ),
            )
    }
}
