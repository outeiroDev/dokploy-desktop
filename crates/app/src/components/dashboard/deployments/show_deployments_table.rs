//! ≈ `components/dashboard/deployments/show-deployments-table.tsx` (`ShowDeploymentsTable`).
//!
//! `deployment.allCentralized` cada 5 s, filtrado polo texto/estado/tipo do pai,
//! columnas ordenables (como `@tanstack/react-table`) e paxinación.

use std::time::Duration;

use dokploy_api::routers::deployment;
use dokploy_api::schema::deployment::DeployedService;
use dokploy_api::schema::{Deployment, ServiceKind};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::badge::{self, Variant as BadgeVariant};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::select::{Select, SelectEvent};
use crate::components::ui::table;
use crate::globals::{color, radius};
use crate::router::{self, Route};
use crate::utils::date::to_locale_string;
use crate::utils::{api, remote_image};

const PAGE_SIZES: [usize; 4] = [10, 25, 50, 100];

const COLUMNS: [table::Column; 8] = [
    table::Column::flex(2.2),
    table::Column::flex(1.2),
    table::Column::flex(1.2),
    table::Column::flex(1.6),
    table::Column::flex(1.6),
    table::Column::flex(0.9),
    table::Column::flex(1.6),
    table::Column::fixed(96.),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortColumn {
    Service,
    Project,
    Environment,
    Server,
    Title,
    Status,
    CreatedAt,
}

/// `getServiceInfo`
struct ServiceInfo<'a> {
    is_application: bool,
    service: &'a DeployedService,
    project_name: &'a str,
    environment_name: &'a str,
    /// Ligazón á pestana `deployments` do servizo.
    route: Route,
}

fn service_info(d: &Deployment) -> Option<ServiceInfo<'_>> {
    // A aplicación ten prioridade; só conta se ten ambiente e proxecto.
    let with_project = |svc: &DeployedService| {
        svc.environment.as_ref().is_some_and(|e| e.project.is_some())
    };
    let (svc, kind) = match (&d.application, &d.compose) {
        (Some(app), _) if with_project(app) => (app, ServiceKind::Application),
        (_, Some(comp)) if with_project(comp) => (comp, ServiceKind::Compose),
        _ => return None,
    };
    let env = svc.environment.as_ref()?;
    let project = env.project.as_ref()?;
    Some(ServiceInfo {
        is_application: kind == ServiceKind::Application,
        service: svc,
        project_name: &project.name,
        environment_name: &env.name,
        route: Route::Service {
            project_id: project.project_id.clone(),
            environment_id: env.environment_id.clone(),
            kind,
            service_id: svc.id.clone(),
            tab: Some("deployments".into()),
        },
    })
}

fn server_name(d: &Deployment) -> Option<&str> {
    d.server
        .as_ref()
        .or(d.application.as_ref().and_then(|a| a.server.as_ref()))
        .or(d.compose.as_ref().and_then(|c| c.server.as_ref()))
        .map(|s| s.name.as_str())
}

fn server_type(d: &Deployment) -> Option<&str> {
    d.server
        .as_ref()
        .or(d.application.as_ref().and_then(|a| a.server.as_ref()))
        .or(d.compose.as_ref().and_then(|c| c.server.as_ref()))
        .and_then(|s| s.server_type.as_deref())
}

fn build_server(d: &Deployment) -> Option<(&str, Option<&str>)> {
    d.build_server
        .as_ref()
        .or(d.application.as_ref().and_then(|a| a.build_server.as_ref()))
        .map(|s| (s.name.as_str(), s.server_type.as_deref()))
}

/// `statusVariants`
fn status_variant(status: &str) -> BadgeVariant {
    match status {
        "running" => BadgeVariant::Yellow,
        "done" => BadgeVariant::Green,
        "error" => BadgeVariant::Red,
        "cancelled" => BadgeVariant::Outline,
        _ => BadgeVariant::Secondary,
    }
}

/// Filtros que viven en `ShowOverviewDeployments`.
pub struct Filters {
    pub search: Entity<InputState>,
    pub status: Entity<Select>,
    pub kind: Entity<Select>,
}

pub struct ShowDeploymentsTable {
    filters: Filters,
    deployments: Option<Vec<Deployment>>,
    sorting: (SortColumn, bool),
    page_size: Entity<Select>,
    page_index: usize,
    _subscriptions: Vec<Subscription>,
    _poll: Task<()>,
}

impl ShowDeploymentsTable {
    pub fn new(filters: Filters, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let page_size = cx.new(|_| {
            Select::new("50", 70.)
                .small()
                .options(PAGE_SIZES.map(|n| (n.to_string(), n.to_string())))
        });
        let images = remote_image::store(cx);
        let subscriptions = vec![
            cx.subscribe_in(&filters.search, window, |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.page_index = 0;
                    cx.notify();
                }
            }),
            cx.subscribe(&filters.status, |this, _, _: &SelectEvent, cx| {
                this.page_index = 0;
                cx.notify();
            }),
            cx.subscribe(&filters.kind, |this, _, _: &SelectEvent, cx| {
                this.page_index = 0;
                cx.notify();
            }),
            cx.subscribe(&page_size, |this, _, _: &SelectEvent, cx| {
                this.page_index = 0;
                cx.notify();
            }),
            cx.observe(&images, |_, _, cx| cx.notify()),
        ];
        // `refetchInterval: 5000`
        let poll = cx.spawn(async move |this, cx| {
            loop {
                let Ok(request) = this.update(cx, |_, cx| {
                    api::call(cx, |c| async move { deployment::all_centralized(&c).await })
                }) else {
                    break;
                };
                let result = request.await;
                let alive = this.update(cx, |this, cx| {
                    match result {
                        Ok(list) => this.deployments = Some(list),
                        Err(err) => {
                            eprintln!("dokploy-desk: deployment.allCentralized: {err:#}");
                            this.deployments.get_or_insert_default();
                        }
                    }
                    cx.notify();
                });
                if alive.is_err() {
                    break;
                }
                cx.background_executor().timer(Duration::from_secs(5)).await;
            }
        });
        Self {
            filters,
            deployments: None,
            sorting: (SortColumn::CreatedAt, true),
            page_size,
            page_index: 0,
            _subscriptions: subscriptions,
            _poll: poll,
        }
    }

    /// `filteredData`
    fn filtered(&self, cx: &App) -> Vec<&Deployment> {
        let Some(list) = &self.deployments else {
            return Vec::new();
        };
        let status = self.filters.status.read(cx).value().clone();
        let kind = self.filters.kind.read(cx).value().clone();
        let query = self.filters.search.read(cx).value().trim().to_lowercase();
        list.iter()
            .filter(|d| status == "all" || d.raw_status() == Some(status.as_ref()))
            .filter(|d| match kind.as_ref() {
                "application" => d.application_id.is_some(),
                "compose" => d.compose_id.is_some(),
                _ => true,
            })
            .filter(|d| {
                if query.is_empty() {
                    return true;
                }
                let Some(info) = service_info(d) else {
                    return false;
                };
                let has = |s: &str| s.to_lowercase().contains(&query);
                has(&info.service.name)
                    || has(info.project_name)
                    || has(info.environment_name)
                    || d.title.as_deref().is_some_and(has)
                    || server_name(d).is_some_and(has)
                    || build_server(d).is_some_and(|(n, _)| has(n))
            })
            .collect()
    }

    /// Valor de ordenación de cada columna (`accessorFn` / `accessorKey`).
    fn sort_key(d: &Deployment, column: SortColumn) -> String {
        let info = service_info(d);
        match column {
            SortColumn::Service => info.map(|i| i.service.name.clone()).unwrap_or_default(),
            SortColumn::Project => info.map(|i| i.project_name.to_string()).unwrap_or_default(),
            SortColumn::Environment => info.map(|i| i.environment_name.to_string()).unwrap_or_default(),
            SortColumn::Server => server_name(d).unwrap_or_default().to_string(),
            SortColumn::Title => d.title.clone().unwrap_or_default(),
            SortColumn::Status => d.raw_status().unwrap_or_default().to_string(),
            SortColumn::CreatedAt => d.created_at.to_rfc3339(),
        }
        .to_lowercase()
    }

    /// `column.toggleSorting(column.getIsSorted() === "asc")`
    fn toggle_sort(&mut self, column: SortColumn, cx: &mut Context<Self>) {
        let desc = self.sorting.0 == column && !self.sorting.1;
        self.sorting = (column, desc);
        cx.notify();
    }

    fn sort_header(&self, label: &'static str, column: SortColumn, cx: &mut Context<Self>) -> AnyElement {
        // `<Button variant="ghost" className="-ml-3 h-8">Label <ArrowUpDown className="ml-2 size-4" /></Button>`
        div()
            .id(label)
            .flex()
            .items_center()
            .h_8()
            .ml(px(-12.))
            .px_3()
            .rounded(radius::lg())
            .cursor_pointer()
            .hover(|s| s.bg(color::alpha(color::muted(), 0.5)))
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_sort(column, cx)))
            .child(label)
            .child(div().ml_2().child(icon(Lucide::ArrowUpDown)))
            .into_any_element()
    }

    fn render_row(&self, i: usize, d: &Deployment, last: bool, cx: &mut Context<Self>) -> AnyElement {
        let info = service_info(d);
        let muted = |text: String| div().text_color(color::muted_foreground()).truncate().child(text);

        let service = match &info {
            None => muted("—".into()).into_any_element(),
            Some(info) => {
                let glyph = match info.service.icon.as_deref().filter(|u| !u.is_empty()) {
                    Some(url) => match remote_image::get(url, cx) {
                        Some(image) => img(image).size_4().flex_shrink_0().object_fit(ObjectFit::Contain).into_any_element(),
                        None => div().size_4().flex_shrink_0().into_any_element(),
                    },
                    None => icon(if info.is_application { Lucide::Globe } else { Lucide::CircuitBoard })
                        .text_color(color::muted_foreground())
                        .into_any_element(),
                };
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .child(glyph)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(div().font_weight(FontWeight::MEDIUM).truncate().child(info.service.name.clone()))
                            .child(
                                badge::badge(
                                    BadgeVariant::Outline,
                                    if info.is_application { "Application" } else { "Compose" },
                                )
                                .text_size(px(10.)),
                            ),
                    )
                    .into_any_element()
            }
        };

        let server = {
            let name = server_name(d);
            let build = build_server(d).filter(|(b, _)| Some(*b) != name);
            if name.is_none() && build.is_none() {
                muted("—".into()).into_any_element()
            } else {
                let type_badge = |t: &str| {
                    badge::badge(BadgeVariant::Outline, t.to_string())
                        .text_size(px(10.))
                        .font_weight(FontWeight::NORMAL)
                };
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .text_sm()
                    .min_w_0()
                    .when_some(name, |el, name| {
                        el.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_1p5()
                                .child(icon(Lucide::Server).size_3p5().text_color(color::muted_foreground()))
                                .child(div().truncate().child(name.to_string()))
                                .children(server_type(d).map(type_badge)),
                        )
                    })
                    .when_some(build, |el, (b, t)| {
                        el.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_1p5()
                                .text_color(color::muted_foreground())
                                .child(div().text_size(px(10.)).child("Build:"))
                                .child(div().truncate().text_xs().child(b.to_string()))
                                .children(t.map(type_badge)),
                        )
                    })
                    .into_any_element()
            }
        };

        let status = d.raw_status().unwrap_or("running").to_string();
        let open = info.map(|info| {
            let route = info.route.clone();
            Button::new(("deployment-open", i))
                .variant(Variant::Ghost)
                .size(Size::Sm)
                .on_click(move |_, window, cx| router::navigate(route.clone(), window, cx))
                .child(icon(Lucide::ExternalLink))
                .child("Open")
        });

        table::column_row(
            ("deployment-row", i),
            &COLUMNS,
            vec![
                service,
                muted(service_info(d).map_or("—".into(), |i| i.project_name.to_string())).into_any_element(),
                muted(service_info(d).map_or("—".into(), |i| i.environment_name.to_string())).into_any_element(),
                server,
                div()
                    .text_sm()
                    .truncate()
                    .max_w(px(200.))
                    .child(d.title.clone().filter(|t| !t.is_empty()).unwrap_or_else(|| "—".into()))
                    .into_any_element(),
                badge::badge(status_variant(&status), status).into_any_element(),
                div()
                    .text_sm()
                    .text_color(color::muted_foreground())
                    .child(to_locale_string(d.created_at))
                    .into_any_element(),
                div().children(open).into_any_element(),
            ],
            last,
        )
        .into_any_element()
    }
}

impl Render for ShowDeploymentsTable {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let min_height = window.viewport_size().height * 0.45;
        if self.deployments.is_none() {
            return div()
                .flex()
                .gap_4()
                .w_full()
                .items_center()
                .justify_center()
                .min_h(min_height)
                .text_color(color::muted_foreground())
                .child(icon(Lucide::LoaderCircle))
                .child("Loading deployments...")
                .into_any_element();
        }

        let mut rows = self.filtered(cx);
        let (column, desc) = self.sorting;
        rows.sort_by(|a, b| {
            let ord = Self::sort_key(a, column).cmp(&Self::sort_key(b, column));
            if desc { ord.reverse() } else { ord }
        });
        let total = rows.len();
        let page_size: usize = self.page_size.read(cx).value().parse().unwrap_or(50);
        let page_count = total.div_ceil(page_size).max(1);
        let page = self.page_index.min(page_count - 1);
        let paged: Vec<&Deployment> = rows.into_iter().skip(page * page_size).take(page_size).collect();

        let head = table::column_header(
            &COLUMNS,
            vec![
                self.sort_header("Service", SortColumn::Service, cx),
                self.sort_header("Project", SortColumn::Project, cx),
                self.sort_header("Environment", SortColumn::Environment, cx),
                self.sort_header("Server", SortColumn::Server, cx),
                self.sort_header("Title", SortColumn::Title, cx),
                self.sort_header("Status", SortColumn::Status, cx),
                self.sort_header("Created", SortColumn::CreatedAt, cx),
                div().into_any_element(),
            ],
        );
        let body: Vec<AnyElement> = if paged.is_empty() {
            vec![
                table::full_row(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .min_h(min_height)
                        .text_color(color::muted_foreground())
                        .child(icon(Lucide::SquareStack).size_8())
                        .child(div().font_weight(FontWeight::MEDIUM).child("No deployments found"))
                        .child(
                            div()
                                .text_sm()
                                .child("Deployments from applications and compose will appear here."),
                        ),
                )
                .into_any_element(),
            ]
        } else {
            paged
                .iter()
                .enumerate()
                .map(|(i, d)| self.render_row(i, d, i + 1 == paged.len(), cx))
                .collect()
        };

        let from = if total == 0 { 0 } else { page * page_size + 1 };
        let to = ((page + 1) * page_size).min(total);
        let footer = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_4()
            .px_4()
            .py_4()
            .border_t_1()
            .border_color(color::border())
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .text_sm()
                    .text_color(color::muted_foreground())
                    .child(div().whitespace_nowrap().child("Rows per page"))
                    .child(self.page_size.clone())
                    .child(div().whitespace_nowrap().child(format!("Showing {from} to {to} of {total} entries"))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("deployments-previous")
                            .variant(Variant::Outline)
                            .size(Size::Sm)
                            .disabled(page == 0)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.page_index = page.saturating_sub(1);
                                cx.notify();
                            }))
                            .child(icon(Lucide::ChevronLeft))
                            .child("Previous"),
                    )
                    .child(
                        Button::new("deployments-next")
                            .variant(Variant::Outline)
                            .size(Size::Sm)
                            .disabled(page + 1 >= page_count)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.page_index = page + 1;
                                cx.notify();
                            }))
                            .child("Next")
                            .child(icon(Lucide::ChevronRight)),
                    ),
            );

        div()
            .flex()
            .flex_col()
            .child(
                // `rounded-md border overflow-x-auto`
                div()
                    .flex()
                    .flex_col()
                    .rounded(radius::md())
                    .border_1()
                    .border_color(color::border())
                    .child(head)
                    .children(body),
            )
            .child(footer)
            .into_any_element()
    }
}

