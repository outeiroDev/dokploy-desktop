//! ≈ `components/dashboard/overview/show-overview-domains.tsx` (`ShowOverviewDomains`).
//!
//! Todos os dominios con filtros (proxecto, estado, SSL, porto), orde, paxinación e
//! o interruptor para activalos/desactivalos (`domain.toggleEnable`).

use dokploy_api::routers::{domain, overview, project};
use dokploy_api::schema::ServiceKind;
use dokploy_api::schema::overview::{DomainSort, OverviewDomain, sort_domains};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;

use super::{empty_state, loading_state, pagination};
use crate::components::shared::date_tooltip::date_tooltip_str as date_tooltip;
use crate::components::ui::badge::{self, Variant as BadgeVariant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::select::{Select, SelectEvent};
use crate::components::ui::switch::switch;
use crate::components::ui::{card, sonner, table};
use crate::globals::color;
use crate::router::{self, Route};
use crate::utils::{api, session};

const PAGE_SIZE_OPTIONS: [usize; 4] = [25, 50, 100, 200];

/// `SORT_OPTIONS`
const SORT_OPTIONS: [(&str, &str, DomainSort); 4] = [
    ("createdAt-desc", "Newest first", DomainSort::CreatedAtDesc),
    ("createdAt-asc", "Oldest first", DomainSort::CreatedAtAsc),
    ("port-asc", "Port (low-high)", DomainSort::PortAsc),
    ("port-desc", "Port (high-low)", DomainSort::PortDesc),
];

/// `COMPOSE_REDEPLOY_TOAST` (`components/dashboard/application/domains/redeploy-hint.tsx`).
const COMPOSE_REDEPLOY_TOAST: &str = "Redeploy the compose to apply the changes.";

const COLUMNS: [table::Column; 9] = [
    table::Column::flex(2.),
    table::Column::flex(2.2),
    table::Column::flex(0.8),
    table::Column::flex(0.7),
    table::Column::flex(1.),
    table::Column::flex(0.9),
    table::Column::flex(1.),
    table::Column::flex(1.2),
    table::Column::fixed(96.).right(),
];

pub struct ShowOverviewDomains {
    domains: Option<Vec<OverviewDomain>>,
    project: Entity<Select>,
    status: Entity<Select>,
    ssl: Entity<Select>,
    port: Entity<Select>,
    sort: Entity<Select>,
    page_size: Entity<Select>,
    page_index: usize,
    toggling: bool,
    _subscriptions: Vec<Subscription>,
    _load: Option<Task<()>>,
}

impl ShowOverviewDomains {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let project = cx.new(|_| Select::new("all", 160.).placeholder("Project").options([("all", "All projects")]));
        let status = cx.new(|_| {
            Select::new("all", 130.).placeholder("Status").options([
                ("all", "All statuses"),
                ("enabled", "Enabled"),
                ("disabled", "Disabled"),
            ])
        });
        let ssl = cx.new(|_| {
            Select::new("all", 130.).placeholder("SSL").options([
                ("all", "HTTP & HTTPS"),
                ("https", "HTTPS only"),
                ("http", "HTTP only"),
            ])
        });
        let port = cx.new(|_| Select::new("all", 120.).placeholder("Port"));
        let sort = cx.new(|_| {
            Select::new("createdAt-desc", 170.)
                .placeholder("Sort by...")
                .options(SORT_OPTIONS.iter().map(|(v, l, _)| (*v, *l)))
        });
        let page_size = cx.new(|_| {
            Select::new("50", 80.)
                .small()
                .options(PAGE_SIZE_OPTIONS.map(|n| (n.to_string(), n.to_string())))
        });

        let mut subscriptions: Vec<Subscription> = [&project, &status, &ssl, &port, &sort]
            .into_iter()
            .map(|s| cx.subscribe(s, |_, _, _: &SelectEvent, cx| cx.notify()))
            .collect();
        subscriptions.push(cx.subscribe(&page_size, |this, _, _: &SelectEvent, cx| {
            this.page_index = 0;
            cx.notify();
        }));
        subscriptions.push(cx.observe(&session::session(cx), |_, _, cx| cx.notify()));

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
            domains: None,
            project,
            status,
            ssl,
            port,
            sort,
            page_size,
            page_index: 0,
            toggling: false,
            _subscriptions: subscriptions,
            _load: None,
        };
        this.reload(cx);
        this
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        let request = api::call(cx, |c| async move { overview::domains(&c).await });
        self._load = Some(cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(domains) => {
                        // `availablePorts`: únicos e ordenados.
                        let mut ports: Vec<i64> = domains.iter().filter_map(|d| d.port).collect();
                        ports.sort_unstable();
                        ports.dedup();
                        let options = std::iter::once(("all".to_string(), "All ports".to_string()))
                            .chain(ports.into_iter().map(|p| (p.to_string(), p.to_string())));
                        this.port.update(cx, |s, cx| s.set_options(options, cx));
                        this.domains = Some(domains);
                    }
                    Err(err) => {
                        eprintln!("dokploy-desk: overview.domains: {err:#}");
                        this.domains.get_or_insert_default();
                    }
                }
                cx.notify();
            })
            .ok();
        }));
    }

    /// `handleToggleEnable`
    fn toggle(&mut self, domain: OverviewDomain, cx: &mut Context<Self>) {
        self.toggling = true;
        cx.notify();
        let id = domain.domain_id.clone();
        let request = api::call(cx, move |c| async move { domain::toggle_enable(&c, &id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.toggling = false;
                match result {
                    Ok(result) => {
                        this.reload(cx);
                        sonner::success(
                            if result.enabled { "Domain enabled" } else { "Domain disabled" },
                            result.requires_redeploy.then(|| COMPOSE_REDEPLOY_TOAST.into()),
                            cx,
                        );
                    }
                    Err(_) => {
                        sonner::error(format!("Error updating \"{}\"", domain.host), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn filtered(&self, cx: &App) -> Vec<OverviewDomain> {
        let Some(domains) = &self.domains else {
            return Vec::new();
        };
        let project = self.project.read(cx).value().clone();
        let status = self.status.read(cx).value().clone();
        let ssl = self.ssl.read(cx).value().clone();
        let port = self.port.read(cx).value().clone();
        let mut list: Vec<OverviewDomain> = domains
            .iter()
            .filter(|d| {
                (project == "all" || d.project_id == project.as_ref())
                    && (status == "all" || (status == "enabled") == d.enabled)
                    && (ssl == "all" || (ssl == "https") == d.https)
                    && (port == "all" || d.port.map(|p| p.to_string()).as_deref() == Some(port.as_ref()))
            })
            .cloned()
            .collect();
        let sort_value = self.sort.read(cx).value().clone();
        let sort = SORT_OPTIONS
            .iter()
            .find(|(v, ..)| *v == sort_value.as_ref())
            .map_or(DomainSort::CreatedAtDesc, |(_, _, s)| *s);
        sort_domains(&mut list, sort);
        list
    }

    fn render_row(&self, i: usize, d: &OverviewDomain, can_toggle: bool, last: bool, cx: &mut Context<Self>) -> AnyElement {
        let mono = |text: String| div().font_family("monospace").text_sm().child(text);
        let route = ServiceKind::from_router(&d.service_owner_type).map(|kind| Route::Service {
            project_id: d.project_id.clone(),
            environment_id: d.environment_id.clone(),
            kind,
            service_id: d.service_owner_id.clone(),
            tab: None,
        });
        let mut service = div()
            .id(("domain-service", i))
            .flex()
            .flex_col()
            .min_w_0()
            .cursor_pointer()
            .child(div().font_weight(FontWeight::MEDIUM).truncate().child(d.service_name.clone()))
            .child(
                div()
                    .text_xs()
                    .text_color(color::muted_foreground())
                    .truncate()
                    .child(format!("{} / {}", d.project_name, d.environment_name)),
            );
        if let Some(route) = route {
            service = service.on_click(move |_, window, cx| router::navigate(route.clone(), window, cx));
        }

        let path = d.path.clone().unwrap_or_default();
        let url = format!("{}://{}{}", if d.https { "https" } else { "http" }, d.host, path);
        let host = div()
            .id(("domain-host", i))
            .flex()
            .items_center()
            .gap_2()
            .min_w_0()
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .hover(|s| s.underline())
            .on_click(move |_, _, cx| cx.open_url(&url))
            .child(div().truncate().child(d.host.clone()))
            .child(icon(Lucide::ExternalLink).size_3());

        let status = if can_toggle {
            let domain = d.clone();
            let enabled = d.enabled;
            div()
                .id(("domain-switch-wrap", i))
                .flex()
                .justify_end()
                .tooltip(move |window, cx| {
                    Tooltip::new(if enabled {
                        "Domain is active. Toggle to disable routing without deleting it."
                    } else {
                        "Domain is disabled and not routed. Toggle to enable it again."
                    })
                    .build(window, cx)
                })
                .child(switch(
                    ("domain-switch", i),
                    d.enabled,
                    self.toggling,
                    cx.listener(move |this, _, _, cx| this.toggle(domain.clone(), cx)),
                ))
                .into_any_element()
        } else {
            badge::badge(
                if d.enabled { BadgeVariant::Outline } else { BadgeVariant::Secondary },
                if d.enabled { "Enabled" } else { "Disabled" },
            )
            .into_any_element()
        };

        // `capitalize`
        let certificate = {
            let mut c = d.certificate_type.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        };

        table::column_row(
            ("domain-row", i),
            &COLUMNS,
            vec![
                service.into_any_element(),
                host.into_any_element(),
                mono(if path.is_empty() { "/".into() } else { path.clone() }).into_any_element(),
                badge::badge(BadgeVariant::Secondary, d.port.map(|p| p.to_string()).unwrap_or_default())
                    .into_any_element(),
                match &d.custom_entrypoint {
                    Some(e) if !e.is_empty() => mono(e.clone()).into_any_element(),
                    _ => div().text_color(color::muted_foreground()).child("—").into_any_element(),
                },
                badge::badge(
                    if d.https { BadgeVariant::Outline } else { BadgeVariant::Secondary },
                    if d.https { "HTTPS" } else { "HTTP" },
                )
                .into_any_element(),
                badge::badge(BadgeVariant::Outline, certificate).into_any_element(),
                date_tooltip(("domain-created", i), &d.created_at),
                status,
            ],
            last,
        )
        .into_any_element()
    }
}

impl Render for ShowOverviewDomains {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // `permissions?.domain.create`
        let can_toggle = session::session(cx).read(cx).permissions.can("domain", "create");
        let filtered = self.filtered(cx);
        let page_size: usize = self.page_size.read(cx).value().parse().unwrap_or(50);
        let page_count = filtered.len().div_ceil(page_size).max(1);
        let page = self.page_index.min(page_count - 1);
        let paged: Vec<&OverviewDomain> = filtered.iter().skip(page * page_size).take(page_size).collect();
        // `availablePorts.length > 0`
        let has_ports = self.domains.as_ref().is_some_and(|d| d.iter().any(|d| d.port.is_some()));

        let mut filters = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(self.project.clone())
            .child(self.status.clone())
            .child(self.ssl.clone());
        if has_ports {
            filters = filters.child(self.port.clone());
        }
        filters = filters.child(self.sort.clone());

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
                    .child("Domains")
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child(format!("({})", filtered.len())),
                    ),
            )
            .child(filters);

        let body = match &self.domains {
            None => loading_state("Loading domains...").into_any_element(),
            Some(_) if filtered.is_empty() => {
                empty_state("No domains match the current filters.").into_any_element()
            }
            Some(_) => {
                let head = table::column_header(
                    &COLUMNS,
                    [
                        "Service",
                        "Host",
                        "Path",
                        "Port",
                        "Entrypoint",
                        "Protocol",
                        "Certificate",
                        "Created",
                        "Status",
                    ]
                    .map(|h| div().child(h).into_any_element())
                    .into(),
                );
                let rows: Vec<AnyElement> = paged
                    .iter()
                    .enumerate()
                    .map(|(i, d)| self.render_row(i, d, can_toggle, i + 1 == paged.len(), cx))
                    .collect();
                let count = filtered.len();
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(div().flex().flex_col().child(head).children(rows))
                    .child(pagination(
                        format!("{count} {} total", if count == 1 { "domain" } else { "domains" }),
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

        card::sidebar_card().child(card::inner().p_6().gap_4().child(header).child(body))
    }
}
