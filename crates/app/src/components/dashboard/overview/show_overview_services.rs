//! ≈ `components/dashboard/overview/show-overview-services.tsx` (`ShowOverviewServices`).
//!
//! Todos os servizos da organización con filtros (texto, proxecto, tipo, estado,
//! servidor), ordenación, paxinación e accións Deploy / Stop con confirmación.

use std::time::{Duration, Instant};

use dokploy_api::routers::{self, overview, project};
use dokploy_api::schema::ServiceKind;
use dokploy_api::schema::overview::{OverviewIcon, OverviewService, ServiceSort, service_icon, sort_services};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{empty_state, loading_state, pagination};
use crate::components::icons::data_tools_icons::db_engine_icon;
use crate::components::shared::date_tooltip::date_tooltip_str as date_tooltip;
use crate::components::shared::status_tooltip::status_tooltip;
use crate::components::ui::alert_dialog::AlertDialog;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::select::{Select, SelectEvent};
use crate::components::ui::{card, dropdown_menu, sonner, table};
use crate::globals::{color, radius};
use crate::router::{self, Route};
use crate::utils::{api, remote_image};

const PAGE_SIZE_OPTIONS: [usize; 4] = [25, 50, 100, 200];

/// `TYPE_LABELS`
const TYPE_LABELS: [(&str, &str); 8] = [
    ("application", "Application"),
    ("postgres", "PostgreSQL"),
    ("mariadb", "MariaDB"),
    ("mongo", "MongoDB"),
    ("mysql", "MySQL"),
    ("redis", "Redis"),
    ("compose", "Compose"),
    ("libsql", "Libsql"),
];

/// `STATUS_LABELS`: "done" é o estado estable (verde), "running" só durante o despregue.
const STATUS_OPTIONS: [(&str, &str); 4] = [
    ("running", "Deploying"),
    ("idle", "Idle"),
    ("done", "Running"),
    ("error", "Error"),
];

/// `SORT_OPTIONS`
const SORT_OPTIONS: [(&str, &str, ServiceSort); 8] = [
    ("lastDeploy-desc", "Recently deployed", ServiceSort::LastDeployDesc),
    ("lastDeploy-asc", "Oldest deployed", ServiceSort::LastDeployAsc),
    ("createdAt-desc", "Newest first", ServiceSort::CreatedAtDesc),
    ("createdAt-asc", "Oldest first", ServiceSort::CreatedAtAsc),
    ("name-asc", "Name (A-Z)", ServiceSort::NameAsc),
    ("name-desc", "Name (Z-A)", ServiceSort::NameDesc),
    ("type-asc", "Type (A-Z)", ServiceSort::TypeAsc),
    ("type-desc", "Type (Z-A)", ServiceSort::TypeDesc),
];

const COLUMNS: [table::Column; 7] = [
    table::Column::flex(3.),
    table::Column::flex(1.2),
    table::Column::flex(0.8),
    table::Column::flex(1.5),
    table::Column::flex(1.3),
    table::Column::flex(1.3),
    table::Column::fixed(96.).right(),
];

fn type_label(kind: &str) -> &str {
    TYPE_LABELS.iter().find(|(k, _)| *k == kind).map_or(kind, |(_, l)| l)
}

/// Os tipos con deploy/stop (`idKeyByType`): libsql non ten.
fn action_kind(kind: &str) -> Option<ServiceKind> {
    ServiceKind::from_router(kind).filter(|k| *k != ServiceKind::Libsql)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Deploy,
    Stop,
}

pub struct ShowOverviewServices {
    services: Option<Vec<OverviewService>>,
    search: Entity<InputState>,
    project: Entity<Select>,
    kind: Entity<Select>,
    status: Entity<Select>,
    server: Entity<Select>,
    sort: Entity<Select>,
    page_size: Entity<Select>,
    page_index: usize,
    open_menu: Option<String>,
    menu_closed_at: Option<Instant>,
    confirm: Option<(OverviewService, Action)>,
    _subscriptions: Vec<Subscription>,
    _load: Option<Task<()>>,
}

impl ShowOverviewServices {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Filter services..."));
        let project = cx.new(|_| Select::new("all", 160.).placeholder("Project").options([("all", "All projects")]));
        let kind = cx.new(|_| {
            Select::new("all", 150.)
                .placeholder("Type")
                .options(std::iter::once(("all", "All types")).chain(TYPE_LABELS))
        });
        let status = cx.new(|_| {
            Select::new("all", 130.)
                .placeholder("Status")
                .options(std::iter::once(("all", "All statuses")).chain(STATUS_OPTIONS))
        });
        let server = cx.new(|_| Select::new("all", 170.).placeholder("Server"));
        let sort = cx.new(|_| {
            Select::new("lastDeploy-desc", 190.)
                .placeholder("Sort by...")
                .options(SORT_OPTIONS.iter().map(|(v, l, _)| (*v, *l)))
        });
        let page_size = cx.new(|_| {
            Select::new("50", 80.)
                .small()
                .options(PAGE_SIZE_OPTIONS.map(|n| (n.to_string(), n.to_string())))
        });

        let images = remote_image::store(cx);
        let mut subscriptions = vec![
            cx.subscribe_in(&search, window, |_, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.observe(&images, |_, _, cx| cx.notify()),
        ];
        for select in [&project, &kind, &status, &server, &sort] {
            subscriptions.push(cx.subscribe(select, |_, _, _: &SelectEvent, cx| cx.notify()));
        }
        subscriptions.push(cx.subscribe(&page_size, |this, _, _: &SelectEvent, cx| {
            this.page_index = 0;
            cx.notify();
        }));

        // `api.project.all` para o selector de proxectos.
        let projects = api::call(cx, |c| async move { project::all(&c).await });
        let project_select = project.clone();
        cx.spawn(async move |_, cx| {
            if let Ok(projects) = projects.await {
                project_select
                    .update(cx, |s, cx| {
                        let options = std::iter::once(("all".to_string(), "All projects".to_string()))
                            .chain(projects.into_iter().map(|p| (p.project_id, p.name)));
                        s.set_options(options, cx);
                    });
            }
        })
        .detach();

        let mut this = Self {
            services: None,
            search,
            project,
            kind,
            status,
            server,
            sort,
            page_size,
            page_index: 0,
            open_menu: None,
            menu_closed_at: None,
            confirm: None,
            _subscriptions: subscriptions,
            _load: None,
        };
        this.reload(cx);
        this
    }

    /// `api.overview.services.useQuery()` / `utils.overview.services.invalidate()`.
    fn reload(&mut self, cx: &mut Context<Self>) {
        let request = api::call(cx, |c| async move { overview::services(&c).await });
        self._load = Some(cx.spawn(async move |this, cx| {
            let services = request.await;
            this.update(cx, |this, cx| {
                match services {
                    Ok(services) => {
                        this.update_server_options(&services, cx);
                        this.services = Some(services);
                    }
                    Err(err) => {
                        eprintln!("dokploy-desk: overview.services: {err:#}");
                        this.services.get_or_insert_default();
                    }
                }
                cx.notify();
            })
            .ok();
        }));
    }

    /// `availableServers` + "Dokploy server" se hai servizos sen servidor.
    fn update_server_options(&self, services: &[OverviewService], cx: &mut Context<Self>) {
        let mut servers: Vec<(String, String)> = Vec::new();
        for s in services {
            if let (Some(id), Some(name)) = (&s.server_id, &s.server_name)
                && !servers.iter().any(|(i, _)| i == id)
            {
                servers.push((id.clone(), name.clone()));
            }
        }
        let without_server = services.iter().any(|s| s.server_id.is_none());
        let mut options = vec![("all".to_string(), "All servers".to_string())];
        if without_server {
            options.push(("dokploy-server".to_string(), "Dokploy server".to_string()));
        }
        options.extend(servers);
        self.server.update(cx, |s, cx| s.set_options(options, cx));
    }

    fn show_server_filter(&self) -> bool {
        self.services.as_ref().is_some_and(|list| {
            list.iter().any(|s| s.server_id.is_none() || s.server_name.is_some())
        })
    }

    /// `filteredServices`
    fn filtered(&self, cx: &App) -> Vec<OverviewService> {
        let Some(services) = &self.services else {
            return Vec::new();
        };
        let query = self.search.read(cx).value().to_lowercase();
        let project = self.project.read(cx).value().clone();
        let kind = self.kind.read(cx).value().clone();
        let status = self.status.read(cx).value().clone();
        let server = self.server.read(cx).value().clone();
        let mut list: Vec<OverviewService> = services
            .iter()
            .filter(|s| {
                s.name.to_lowercase().contains(&query)
                    && (project == "all" || s.project_id == project.as_ref())
                    && (kind == "all" || s.kind == kind.as_ref())
                    && (status == "all" || s.status.as_deref() == Some(status.as_ref()))
                    && (server == "all"
                        || (server == "dokploy-server" && s.server_id.is_none())
                        || s.server_id.as_deref() == Some(server.as_ref()))
            })
            .cloned()
            .collect();
        let sort_value = self.sort.read(cx).value().clone();
        let sort = SORT_OPTIONS
            .iter()
            .find(|(v, ..)| *v == sort_value.as_ref())
            .map_or(ServiceSort::LastDeployDesc, |(_, _, s)| *s);
        sort_services(&mut list, sort);
        list
    }

    /// `handleAction` con `toast.promise`.
    fn handle_action(&mut self, service: OverviewService, action: Action, cx: &mut Context<Self>) {
        let Some(kind) = action_kind(&service.kind) else {
            return;
        };
        let (loading, success, error) = match action {
            Action::Deploy => ("Deploying", "queued for deployment", "deploying"),
            Action::Stop => ("Stopping", "stopped", "stopping"),
        };
        let name = service.name.clone();
        let toast = sonner::loading(format!("{loading} {name}..."), cx);
        let id = service.id.clone();
        let request = api::call(cx, move |c| async move {
            match action {
                Action::Deploy => routers::deploy(&c, kind, &id).await,
                Action::Stop => routers::stop(&c, kind, &id).await,
            }
        });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| match result {
                Ok(()) => {
                    sonner::resolve(toast, sonner::Kind::Success, format!("{name} {success} successfully"), cx);
                    this.reload(cx);
                }
                Err(err) => {
                    sonner::resolve(toast, sonner::Kind::Error, format!("Error {error} {name}: {err:#}"), cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn toggle_menu(&mut self, id: &str, cx: &mut Context<Self>) {
        let just_closed = self
            .menu_closed_at
            .is_some_and(|t| t.elapsed() < Duration::from_millis(200));
        if self.open_menu.as_deref() == Some(id) || just_closed {
            self.open_menu = None;
        } else {
            self.open_menu = Some(id.to_string());
        }
        cx.notify();
    }

    fn render_icon(service: &OverviewService, cx: &mut App) -> AnyElement {
        let size = px(20.);
        match service_icon(service) {
            OverviewIcon::Db(engine) => db_engine_icon(&engine, size)
                .map_or_else(|| div().size(size).into_any_element(), IntoElement::into_any_element),
            OverviewIcon::Custom(url) => match remote_image::get(&url, cx) {
                Some(image) => img(image)
                    .size_5()
                    .flex_shrink_0()
                    .rounded(radius::sm())
                    .object_fit(ObjectFit::Contain)
                    .into_any_element(),
                None => div().size_5().flex_shrink_0().into_any_element(),
            },
            OverviewIcon::Generic(kind) if kind == "compose" => {
                icon(Lucide::CircuitBoard).size_5().into_any_element()
            }
            _ => icon(Lucide::Globe).size_5().into_any_element(),
        }
    }

    fn render_row(&self, i: usize, service: &OverviewService, last: bool, cx: &mut Context<Self>) -> AnyElement {
        let route = ServiceKind::from_router(&service.kind).map(|kind| Route::Service {
            project_id: service.project_id.clone(),
            environment_id: service.environment_id.clone(),
            kind,
            service_id: service.id.clone(),
            tab: None,
        });
        let service_cell = div()
            .id(("svc-link", i))
            .flex()
            .items_center()
            .gap_2()
            .min_w_0()
            .cursor_pointer()
            .when_some(route, |el, route| {
                el.on_click(move |_, window, cx| router::navigate(route.clone(), window, cx))
            })
            .child(Self::render_icon(service, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(div().font_weight(FontWeight::MEDIUM).truncate().child(service.name.clone()))
                    .child(
                        div()
                            .text_xs()
                            .text_color(color::muted_foreground())
                            .truncate()
                            .child(format!("{} / {}", service.project_name, service.environment_name)),
                    ),
            );

        let server = div()
            .flex()
            .items_center()
            .gap_1p5()
            .min_w_0()
            .text_color(color::muted_foreground())
            .child(icon(Lucide::Server).size_3p5())
            .child(
                div()
                    .truncate()
                    .child(service.server_name.clone().unwrap_or_else(|| "Dokploy server".into())),
            );

        let last_deploy = match &service.last_deploy_at {
            Some(date) => date_tooltip(("svc-last", i), date),
            None => div().text_color(color::muted_foreground()).child("—").into_any_element(),
        };

        let actions = action_kind(&service.kind).map(|_| self.render_menu(i, service, cx));

        table::column_row(
            ("svc-row", i),
            &COLUMNS,
            vec![
                service_cell.into_any_element(),
                div().child(type_label(&service.kind).to_string()).into_any_element(),
                status_tooltip(("svc-status", i), service.status.as_deref(), px(10.)),
                server.into_any_element(),
                date_tooltip(("svc-created", i), &service.created_at),
                last_deploy,
                div().children(actions).into_any_element(),
            ],
            last,
        )
        .into_any_element()
    }

    /// `DropdownMenu` da fila: Deploy / Stop, cada un cun `DialogAction`.
    fn render_menu(&self, i: usize, service: &OverviewService, cx: &mut Context<Self>) -> AnyElement {
        let id = service.id.clone();
        let open = self.open_menu.as_deref() == Some(id.as_str());
        let trigger = Button::new(("svc-menu", i))
            .variant(Variant::Ghost)
            .size(Size::IconXs)
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_menu(&id, cx)))
            .child(icon(Lucide::Ellipsis));

        let menu = open.then(|| {
            let (deploy, stop) = (service.clone(), service.clone());
            let content = dropdown_menu::content()
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.open_menu = None;
                    this.menu_closed_at = Some(Instant::now());
                    cx.notify();
                }))
                .child(dropdown_menu::label(service.name.clone()))
                .child(
                    dropdown_menu::item("svc-menu-deploy")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_menu = None;
                            this.confirm = Some((deploy.clone(), Action::Deploy));
                            cx.notify();
                        }))
                        .child(icon(Lucide::RefreshCw))
                        .child("Deploy"),
                )
                .child(
                    dropdown_menu::item("svc-menu-stop")
                        // `text-orange-500`
                        .text_color(rgb(0xff6900))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_menu = None;
                            this.confirm = Some((stop.clone(), Action::Stop));
                            cx.notify();
                        }))
                        .child(icon(Lucide::Ban))
                        .child("Stop"),
                );
            dropdown_menu::popover_below(true, content)
        });

        div().relative().child(trigger).children(menu).into_any_element()
    }

    fn render_confirm(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (service, action) = self.confirm.clone()?;
        let this = cx.entity().downgrade();
        let cancel = this.clone();
        let dialog = match action {
            Action::Deploy => AlertDialog::new(
                "Deploy Service",
                format!("Are you sure you want to deploy \"{}\"?", service.name),
            )
            .default_type(),
            Action::Stop => AlertDialog::new(
                "Stop Service",
                format!("Are you sure you want to stop \"{}\"?", service.name),
            ),
        };
        Some(
            dialog
                .on_cancel(move |_, cx| {
                    cancel
                        .update(cx, |this, cx| {
                            this.confirm = None;
                            cx.notify();
                        })
                        .ok();
                })
                .on_confirm(move |_, cx| {
                    this.update(cx, |this, cx| {
                        this.confirm = None;
                        this.handle_action(service.clone(), action, cx);
                    })
                    .ok();
                })
                .render(window)
                .into_any_element(),
        )
    }
}

impl Render for ShowOverviewServices {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let filtered = self.filtered(cx);
        let page_size: usize = self.page_size.read(cx).value().parse().unwrap_or(50);
        let page_count = filtered.len().div_ceil(page_size).max(1);
        // `pageIndex` axústase ao número de páxinas en cada render.
        let page = self.page_index.min(page_count - 1);
        let paged: Vec<&OverviewService> = filtered.iter().skip(page * page_size).take(page_size).collect();

        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap_1()
                    .text_lg()
                    .font_weight(FontWeight::MEDIUM)
                    .child("Services")
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child(format!("({})", filtered.len())),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        Input::new(&self.search)
                            .w(px(200.))
                            .h(px(40.))
                            .rounded(radius::lg())
                            .suffix(icon(Lucide::Search).text_color(color::muted_foreground())),
                    )
                    .child(self.project.clone())
                    .child(self.kind.clone())
                    .child(self.status.clone())
                    .when(self.show_server_filter(), |el| el.child(self.server.clone()))
                    .child(self.sort.clone()),
            );

        let body = match &self.services {
            None => loading_state("Loading services...").into_any_element(),
            Some(_) if filtered.is_empty() => {
                empty_state("No services match the current filters.").into_any_element()
            }
            Some(_) => {
                let head = table::column_header(
                    &COLUMNS,
                    ["Service", "Type", "Status", "Server", "Created", "Last Deploy", "Actions"]
                        .map(|h| div().child(h).into_any_element())
                        .into(),
                );
                let rows: Vec<AnyElement> = paged
                    .iter()
                    .enumerate()
                    .map(|(i, s)| self.render_row(i, s, i + 1 == paged.len(), cx))
                    .collect();
                let count = filtered.len();
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(div().flex().flex_col().child(head).children(rows))
                    .child(pagination(
                        format!("{count} {} total", if count == 1 { "service" } else { "services" }),
                        self.page_size.clone(),
                        page,
                        page_count,
                        cx.listener(move |this, _, _, cx| {
                            this.page_index = page.saturating_sub(1);
                            cx.notify();
                        }),
                        cx.listener(move |this, _, _, cx| {
                            this.page_index = page + 1;
                            cx.notify();
                        }),
                    ))
                    .into_any_element()
            }
        };

        card::sidebar_card()
            .child(card::inner().p_6().gap_4().child(header).child(body))
            .children(self.render_confirm(window, cx))
    }
}
