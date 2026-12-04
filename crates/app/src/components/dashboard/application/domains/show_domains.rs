//! ≈ `domains/show-domains.tsx` (`ShowDomains`): os dominios dunha aplicación ou dun
//! compose, en tarxetas ou en táboa (a vista gárdase en `domains-view-mode`).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use dokploy_api::routers::{self as routers, domain, settings};
use dokploy_api::schema::ServiceKind;
use dokploy_api::schema::domain::Domain;
use dokploy_api::schema::service::ServiceOne;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::columns::{self, Column, LONG, SHORT, icon_badge, locale_date, validation_badge};
use super::compose_services::api_message;
use super::dns_helper_modal::{DnsDomain, dns_helper_button};
use super::handle_domain::{self, DomainType, Target};
use super::handle_forward_auth::forward_auth_button;
use super::redeploy_hint::{COMPOSE_REDEPLOY_TOAST, compose_redeploy_alert};
use crate::components::shared::dialog_action;
use crate::components::ui::badge::Variant as BadgeVariant;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::card::{card, card_content, card_header, card_title, description};
use crate::components::ui::icon::{Lucide, icon, trash_2};
use crate::components::ui::sonner;
use crate::components::ui::switch::switch;
use crate::components::ui::table;
use crate::globals::{color, radius};
use crate::utils::{Callback, api, session, storage};

const VIEW_MODE_KEY: &str = "domains-view-mode";
const PAGE_SIZE: usize = 10;

/// `ValidationState`
#[derive(Clone, Default)]
pub struct ValidationState {
    pub is_loading: bool,
    pub is_valid: Option<bool>,
    pub error: Option<String>,
    pub message: Option<String>,
    pub cdn_provider: Option<String>,
    pub ip_mismatch: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ViewMode {
    Grid,
    Table,
}

pub struct ShowDomains {
    id: String,
    domain_type: DomainType,
    /// `application.one` / `compose.one`
    service: Option<ServiceOne>,
    /// `settings.getIp`
    ip: Option<String>,
    /// `None` mentres carga.
    domains: Option<Vec<Domain>>,
    validation: HashMap<String, ValidationState>,
    view_mode: ViewMode,
    filter: Entity<InputState>,
    /// `SortingState`: columna e se é descendente.
    sorting: Option<(Column, bool)>,
    hidden: HashSet<Column>,
    page: usize,
    removing: bool,
    toggling: bool,
    _subscriptions: Vec<Subscription>,
    _load: Option<Task<()>>,
}

impl ShowDomains {
    pub fn new(kind: ServiceKind, id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let domain_type = if kind == ServiceKind::Compose { DomainType::Compose } else { DomainType::Application };
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Filter by host..."));
        let session = session::session(cx);
        let subscriptions = vec![
            cx.observe(&session, |_, _, cx| cx.notify()),
            cx.subscribe(&filter, |this, _, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    this.page = 0;
                    cx.notify();
                }
            }),
        ];
        let view_mode = match storage::get(VIEW_MODE_KEY).as_deref() {
            Some("table") => ViewMode::Table,
            _ => ViewMode::Grid,
        };

        let service_id = id.clone();
        let one = api::call(cx, move |c| async move { routers::one(&c, kind, &service_id).await });
        cx.spawn(async move |this, cx| {
            if let Ok(service) = one.await {
                this.update(cx, |this, cx| {
                    this.service = Some(service);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
        let ip = api::call(cx, |c| async move { settings::get_ip(&c).await });
        cx.spawn(async move |this, cx| {
            if let Ok(ip) = ip.await {
                this.update(cx, |this, cx| {
                    this.ip = Some(ip);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();

        let mut this = Self {
            id,
            domain_type,
            service: None,
            ip: None,
            domains: None,
            validation: HashMap::new(),
            view_mode,
            filter,
            sorting: None,
            hidden: HashSet::new(),
            page: 0,
            removing: false,
            toggling: false,
            _subscriptions: subscriptions,
            _load: None,
        };
        this.refetch(cx);
        this
    }

    /// `refetch()` de `domain.byApplicationId` / `domain.byComposeId`.
    fn refetch(&mut self, cx: &mut Context<Self>) {
        let (id, compose) = (self.id.clone(), self.domain_type == DomainType::Compose);
        let request = api::call(cx, move |c| async move {
            if compose {
                domain::by_compose_id(&c, &id).await
            } else {
                domain::by_application_id(&c, &id).await
            }
        });
        self._load = Some(cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.domains = Some(result.unwrap_or_default());
                cx.notify();
            })
            .ok();
        }));
    }

    fn on_changed(&self, cx: &Context<Self>) -> Callback {
        let this = cx.entity().downgrade();
        Rc::new(move |_, cx| {
            this.update(cx, |this, cx| this.refetch(cx)).ok();
        })
    }

    fn can(&self, action: &str, cx: &App) -> bool {
        session::session(cx).read(cx).permissions.can("domain", action)
    }

    /// `application?.server?.ipAddress || ip`
    fn server_ip(&self) -> Option<String> {
        self.service
            .as_ref()
            .and_then(|s| s.server.as_ref())
            .map(|s| s.ip_address.clone())
            .filter(|ip| !ip.is_empty())
            .or_else(|| self.ip.clone())
    }

    fn target(&self) -> Target {
        Target {
            id: self.id.clone(),
            domain_type: self.domain_type,
            service: self.service.clone().unwrap_or_default(),
        }
    }

    fn toggle_view(&mut self, cx: &mut Context<Self>) {
        self.view_mode = match self.view_mode {
            ViewMode::Grid => ViewMode::Table,
            ViewMode::Table => ViewMode::Grid,
        };
        storage::set(VIEW_MODE_KEY, if self.view_mode == ViewMode::Table { "table" } else { "grid" });
        cx.notify();
    }

    /// `handleValidateDomain(host)`
    fn validate(&mut self, host: String, cx: &mut Context<Self>) {
        self.validation.insert(host.clone(), ValidationState { is_loading: true, ..Default::default() });
        cx.notify();
        let (h, server_id) = (host.clone(), self.service.as_ref().and_then(|s| s.server_id.clone()));
        let request = api::call(cx, move |c| async move { domain::validate_domain(&c, &h, server_id.as_deref()).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                let state = match result {
                    Ok(r) => ValidationState {
                        is_loading: false,
                        is_valid: Some(r.is_valid),
                        message: r.error.clone().filter(|_| r.is_valid),
                        error: r.error,
                        cdn_provider: r.cdn_provider,
                        ip_mismatch: r.ip_mismatch,
                    },
                    Err(err) => ValidationState {
                        is_valid: Some(false),
                        error: Some(api_message(&err)).filter(|m| !m.is_empty()).or(Some("Failed to validate domain".into())),
                        ..Default::default()
                    },
                };
                this.validation.insert(host, state);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `handleToggleEnable(domainId)`
    fn toggle_enable(&mut self, domain_id: String, cx: &mut Context<Self>) {
        self.toggling = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { domain::toggle_enable(&c, &domain_id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.toggling = false;
                match result {
                    Ok(r) => {
                        this.refetch(cx);
                        sonner::success(
                            if r.enabled { "Domain enabled" } else { "Domain disabled" },
                            r.requires_redeploy.then(|| COMPOSE_REDEPLOY_TOAST.into()),
                            cx,
                        );
                    }
                    Err(_) => {
                        sonner::error("Error updating the domain", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `handleDeleteDomain(domainId)`
    fn delete(&mut self, domain_id: String, cx: &mut Context<Self>) {
        self.removing = true;
        cx.notify();
        let compose = self.domain_type == DomainType::Compose;
        let request = api::call(cx, move |c| async move { domain::delete(&c, &domain_id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.removing = false;
                match result {
                    Ok(()) => {
                        this.refetch(cx);
                        sonner::success(
                            "Domain deleted successfully",
                            compose.then(|| COMPOSE_REDEPLOY_TOAST.into()),
                            cx,
                        );
                    }
                    Err(_) => {
                        sonner::error("Error deleting domain", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    // --- Botóns ---

    fn add_button(&self, id: &'static str, cx: &Context<Self>) -> Button {
        let (target, on_saved) = (self.target(), self.on_changed(cx));
        Button::new(id)
            .on_click(move |_, window, cx| handle_domain::open(target.clone(), None, on_saved.clone(), window, cx))
            .child(icon(Lucide::Globe))
            .child("Add Domain")
    }

    fn edit_button(&self, id: impl Into<ElementId>, domain_id: &str, small: bool, cx: &Context<Self>) -> Button {
        let (target, on_saved, domain_id) = (self.target(), self.on_changed(cx), domain_id.to_string());
        Button::new(id)
            .variant(Variant::Ghost)
            .size(Size::Icon)
            .when(small, |b| b.size_8())
            .on_click(move |_, window, cx| {
                handle_domain::open(target.clone(), Some(domain_id.clone()), on_saved.clone(), window, cx)
            })
            .child(icon(Lucide::SquarePen).size_3p5().text_color(color::primary()))
    }

    fn delete_button(&self, id: impl Into<ElementId>, domain_id: &str, small: bool, cx: &Context<Self>) -> Button {
        let (this, domain_id) = (cx.entity().downgrade(), domain_id.to_string());
        Button::new(id)
            .variant(Variant::Ghost)
            .size(Size::Icon)
            .when(small, |b| b.size_8())
            .loading(self.removing)
            .on_click(move |_, window, cx| {
                let (this, domain_id) = (this.clone(), domain_id.clone());
                dialog_action::confirm(
                    window,
                    cx,
                    "Delete Domain",
                    "Are you sure you want to delete this domain?",
                    move |_, cx| {
                        this.update(cx, |this, cx| this.delete(domain_id.clone(), cx)).ok();
                    },
                );
            })
            .when(!self.removing, |b| b.child(trash_2().text_color(color::primary())))
    }

    fn dns_button(&self, id: impl Into<ElementId>, d: &Domain) -> Button {
        dns_helper_button(
            id,
            DnsDomain {
                host: d.host.clone(),
                https: d.https,
                path: d.path.clone().filter(|p| !p.is_empty()),
            },
            self.server_ip(),
        )
    }

    fn enable_switch(&self, id: impl Into<ElementId>, d: &Domain, cx: &Context<Self>) -> Stateful<Div> {
        let tip = if d.enabled {
            "Domain is active. Toggle to disable routing without deleting it."
        } else {
            "Domain is disabled and not routed. Toggle to enable it again."
        };
        let domain_id = d.domain_id.clone();
        let id: ElementId = id.into();
        div()
            .id(id.clone())
            .flex()
            .flex_shrink_0()
            .items_center()
            .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
            .child(switch(
                ElementId::Name(format!("{id}-switch").into()),
                d.enabled,
                self.toggling,
                cx.listener(move |this, _, _, cx| this.toggle_enable(domain_id.clone(), cx)),
            ))
    }

    fn validate_badge(&self, ix: usize, d: &Domain, texts: &columns::ValidationTexts, cx: &Context<Self>) -> Stateful<Div> {
        let host = d.host.clone();
        let this = cx.entity().downgrade();
        validation_badge(
            ElementId::NamedInteger("domain-validate".into(), ix as u64),
            self.validation.get(&d.host),
            texts,
            move |_, _, cx| {
                this.update(cx, |this, cx| this.validate(host.clone(), cx)).ok();
            },
        )
    }

    // --- Vista en tarxetas ---

    fn domain_card(&self, ix: usize, d: &Domain, cx: &Context<Self>) -> Div {
        let can_create = self.can("create", cx);
        let can_delete = self.can("delete", cx);
        let license = session::session(cx).read(cx).have_valid_license;
        let tip_badge = |id: &'static str, b: Div, tip: &'static str| {
            b.id(ElementId::NamedInteger(id.into(), ix as u64))
                .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
        };

        let actions = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .when(!d.host.contains("sslip.io"), |el| el.child(self.dns_button(("card-dns", ix), d)))
            .when(can_create, |el| el.child(self.edit_button(("card-edit", ix), &d.domain_id, false, cx)))
            .when(can_create && self.domain_type == DomainType::Application && license, |el| {
                el.child(forward_auth_button(
                    ("card-sso", ix),
                    d.domain_id.clone(),
                    self.id.clone(),
                    d.forward_auth_enabled,
                    self.on_changed(cx),
                ))
            })
            .when(can_delete, |el| el.child(self.delete_button(("card-delete", ix), &d.domain_id, false, cx)));

        let details = div()
            .flex()
            .flex_wrap()
            .gap_3()
            .child(tip_badge(
                "badge-path",
                icon_badge(
                    BadgeVariant::Secondary,
                    Some(Lucide::Info),
                    format!("Path: {}", d.path.clone().filter(|p| !p.is_empty()).unwrap_or_else(|| "/".into())),
                ),
                "URL path for this service",
            ))
            .child(tip_badge(
                "badge-port",
                icon_badge(
                    BadgeVariant::Secondary,
                    Some(Lucide::Info),
                    format!("Port: {}", d.port.map(|p| p.to_string()).unwrap_or_default()),
                ),
                "Container port exposed",
            ))
            .child(tip_badge(
                "badge-https",
                icon_badge(
                    if d.https { BadgeVariant::Outline } else { BadgeVariant::Secondary },
                    None,
                    if d.https { "HTTPS" } else { "HTTP" },
                ),
                if d.https { "Secure HTTPS connection" } else { "Standard HTTP connection" },
            ))
            .when_some(d.certificate_type.clone().filter(|c| !c.is_empty()), |el, cert| {
                el.child(tip_badge(
                    "badge-cert",
                    icon_badge(BadgeVariant::Outline, None, format!("Cert: {cert}")),
                    "SSL Certificate Provider",
                ))
            })
            .children(d.middlewares.clone().unwrap_or_default().into_iter().enumerate().map(|(mix, m)| {
                icon_badge(BadgeVariant::Secondary, Some(Lucide::Info), format!("Middleware: {m}"))
                    .id(ElementId::NamedInteger(format!("badge-mw-{ix}").into(), mix as u64))
                    .tooltip(|window, cx| Tooltip::new("Traefik middleware reference").build(window, cx))
            }))
            .child(self.validate_badge(ix, d, &LONG, cx));

        // `<Card className="relative overflow-hidden w-full border bg-transparent h-fit">`
        card()
            .relative()
            .overflow_hidden()
            .w_full()
            .bg(transparent_black())
            .border_color(color::border())
            .when(!d.enabled, |el| el.opacity(0.6))
            .child(
                div()
                    .p_6()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_y_2()
                            .child(match d.service_name.clone().filter(|s| !s.is_empty()) {
                                Some(name) => icon_badge(BadgeVariant::Outline, Some(Lucide::Server), name),
                                None => div(),
                            })
                            .child(actions),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .text_base()
                                    .child(columns::host_link(("card-host", ix), d, px(16.))),
                            )
                            .when(can_create, |el| el.child(self.enable_switch(("card-enable", ix), d, cx))),
                    )
                    .child(details),
            )
    }

    // --- Vista en táboa ---

    fn visible_columns(&self) -> Vec<Column> {
        Column::all(self.domain_type == DomainType::Compose)
            .into_iter()
            .filter(|c| !self.hidden.contains(c))
            .collect()
    }

    /// Filas filtradas por host e ordenadas.
    fn rows(&self, cx: &App) -> Vec<(usize, Domain)> {
        let query = self.filter.read(cx).value().to_lowercase();
        let mut rows: Vec<(usize, Domain)> = self
            .domains
            .clone()
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .filter(|(_, d)| d.host.to_lowercase().contains(&query))
            .collect();
        if let Some((column, desc)) = self.sorting {
            rows.sort_by(|(_, a), (_, b)| {
                let o = column.compare(a, b);
                if desc { o.reverse() } else { o }
            });
        }
        rows
    }

    fn cell(&self, column: Column, ix: usize, d: &Domain, cx: &Context<Self>) -> AnyElement {
        let muted = color::muted_foreground();
        match column {
            Column::ServiceName => match d.service_name.clone().filter(|s| !s.is_empty()) {
                Some(name) => icon_badge(BadgeVariant::Outline, Some(Lucide::Server), name).into_any_element(),
                None => div().into_any_element(),
            },
            Column::Host => columns::host_link(("row-host", ix), d, px(12.)).into_any_element(),
            Column::Path => div()
                .font_family("monospace")
                .text_sm()
                .child(d.path.clone().filter(|p| !p.is_empty()).unwrap_or_else(|| "/".into()))
                .into_any_element(),
            Column::Port => icon_badge(
                BadgeVariant::Secondary,
                None,
                d.port.map(|p| p.to_string()).unwrap_or_default(),
            )
            .into_any_element(),
            Column::CustomEntrypoint => match d.custom_entrypoint.clone().filter(|e| !e.is_empty()) {
                Some(e) => div().font_family("monospace").text_sm().child(e).into_any_element(),
                None => div().text_color(muted).child("-").into_any_element(),
            },
            Column::Https => icon_badge(
                if d.https { BadgeVariant::Outline } else { BadgeVariant::Secondary },
                None,
                if d.https { "HTTPS" } else { "HTTP" },
            )
            .into_any_element(),
            Column::Certificate => div()
                .flex()
                .items_center()
                .gap_2()
                .when_some(d.certificate_type.clone().filter(|c| !c.is_empty()), |el, cert| {
                    el.child(icon_badge(BadgeVariant::Outline, None, capitalize(&cert)))
                })
                .when(!d.host.contains("sslip.io"), |el| el.child(self.validate_badge(ix, d, &SHORT, cx)))
                .into_any_element(),
            Column::CreatedAt => div()
                .text_sm()
                .text_color(muted)
                .child(locale_date(d.created_at.as_deref()))
                .into_any_element(),
            Column::Status => {
                if self.can("create", cx) {
                    self.enable_switch(("row-enable", ix), d, cx).into_any_element()
                } else {
                    icon_badge(
                        if d.enabled { BadgeVariant::Outline } else { BadgeVariant::Secondary },
                        None,
                        if d.enabled { "Enabled" } else { "Disabled" },
                    )
                    .into_any_element()
                }
            }
            Column::Actions => div()
                .flex()
                .items_center()
                .gap_2()
                .when(!d.host.contains("sslip.io"), |el| el.child(self.dns_button(("row-dns", ix), d)))
                .when(self.can("create", cx), |el| el.child(self.edit_button(("row-edit", ix), &d.domain_id, true, cx)))
                .when(self.can("delete", cx), |el| {
                    el.child(self.delete_button(("row-delete", ix), &d.domain_id, true, cx))
                })
                .into_any_element(),
        }
    }

    fn header_cell(&self, column: Column, cx: &Context<Self>) -> AnyElement {
        let (label, sortable) = column.header();
        if !sortable {
            return div().child(label).into_any_element();
        }
        // `column.toggleSorting(column.getIsSorted() === "asc")`
        Button::new(SharedString::from(format!("sort-{}", column.id())))
            .variant(Variant::Ghost)
            .on_click(cx.listener(move |this, _, _, cx| {
                let asc = matches!(this.sorting, Some((c, false)) if c == column);
                this.sorting = Some((column, asc));
                cx.notify();
            }))
            .child(label)
            .child(icon(Lucide::ArrowUpDown).ml_2())
            .into_any_element()
    }

    fn columns_menu(&self, cx: &Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let compose = self.domain_type == DomainType::Compose;
        Popover::new("domain-columns-menu")
            .anchor(Anchor::TopRight)
            .trigger(
                Button::new("domain-columns")
                    .variant(Variant::Outline)
                    .child("Columns")
                    .child(div().ml_2().child(icon(Lucide::ChevronDown))),
            )
            .p_1()
            .content(move |_, _, cx| {
                let hidden = entity.read(cx).hidden.clone();
                div().flex().flex_col().min_w(px(128.)).children(
                    Column::all(compose).into_iter().filter(|c| c.can_hide()).map(|column| {
                        let entity = entity.clone();
                        let checked = !hidden.contains(&column);
                        div()
                            .id(column.id())
                            .relative()
                            .flex()
                            .items_center()
                            .gap_2()
                            .py_1p5()
                            .pr_2()
                            .pl_8()
                            .rounded(radius::sm())
                            .text_sm()
                            .cursor_pointer()
                            .hover(|s| s.bg(color::secondary()))
                            .on_click(move |_, _, cx| {
                                entity.update(cx, |this, cx| {
                                    if !this.hidden.remove(&column) {
                                        this.hidden.insert(column);
                                    }
                                    cx.notify();
                                })
                            })
                            .when(checked, |el| el.child(div().absolute().left_2().child(icon(Lucide::Check))))
                            .child(column.menu_label())
                    }),
                )
            })
    }

    fn table_view(&self, cx: &Context<Self>) -> Div {
        let columns = self.visible_columns();
        let widths: Vec<table::Column> = columns.iter().map(|c| c.width()).collect();
        let rows = self.rows(cx);
        let pages = rows.len().div_ceil(PAGE_SIZE).max(1);
        let page = self.page.min(pages - 1);
        let page_rows: Vec<(usize, Domain)> = rows.into_iter().skip(page * PAGE_SIZE).take(PAGE_SIZE).collect();
        let count = page_rows.len();

        let header = table::column_header(&widths, columns.iter().map(|c| self.header_cell(*c, cx)).collect());
        let body: Vec<AnyElement> = if page_rows.is_empty() {
            vec![
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .h_24()
                    .w_full()
                    .text_sm()
                    .child("No results.")
                    .into_any_element(),
            ]
        } else {
            page_rows
                .iter()
                .enumerate()
                .map(|(i, (ix, d))| {
                    let cells = columns.iter().map(|c| self.cell(*c, *ix, d, cx)).collect();
                    table::column_row(("domain-row", *ix), &widths, cells, i + 1 == count).into_any_element()
                })
                .collect()
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().w_full().max_w(px(384.)).child(Input::new(&self.filter).h_10()))
                    .child(div().ml_auto().child(self.columns_menu(cx))),
            )
            .child(
                div()
                    .id("domains-table-scroll")
                    .overflow_x_scroll()
                    .child(table::table().min_w(px(900.)).child(header).children(body)),
            )
            .child(
                div().flex().items_center().justify_end().gap_2().py_4().child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            Button::new("domains-prev")
                                .variant(Variant::Outline)
                                .size(Size::Sm)
                                .disabled(page == 0)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.page = this.page.saturating_sub(1);
                                    cx.notify();
                                }))
                                .child("Previous"),
                        )
                        .child(
                            Button::new("domains-next")
                                .variant(Variant::Outline)
                                .size(Size::Sm)
                                .disabled(page + 1 >= pages)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.page = (page + 1).min(pages - 1);
                                    cx.notify();
                                }))
                                .child("Next"),
                        ),
                ),
            )
    }
}

/// `className="capitalize"`
fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or_default()
}

impl Render for ShowDomains {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let can_create = self.can("create", cx);
        let has_domains = self.domains.as_ref().is_some_and(|d| !d.is_empty());
        let muted = color::muted_foreground();

        let header_buttons = has_domains.then(|| {
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(
                    Button::new("domains-view-mode")
                        .variant(Variant::Outline)
                        .size(Size::Icon)
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_view(cx)))
                        .child(icon(if self.view_mode == ViewMode::Grid {
                            Lucide::LayoutList
                        } else {
                            Lucide::LayoutGrid
                        })),
                )
                .when(can_create, |el| el.child(self.add_button("add-domain", cx)))
        });

        let body: AnyElement = match &self.domains {
            None => div()
                .flex()
                .w_full()
                .gap_4()
                .min_h(viewport.height * 0.4)
                .items_center()
                .justify_center()
                .child(icon(Lucide::LoaderCircle).size_5().text_color(muted))
                .child(div().text_base().text_color(muted).child("Loading domains..."))
                .into_any_element(),
            Some(list) if list.is_empty() => div()
                .flex()
                .flex_col()
                .w_full()
                .gap_3()
                .min_h(viewport.height * 0.4)
                .items_center()
                .justify_center()
                .child(icon(Lucide::Globe).size_8().text_color(muted))
                .child(
                    div()
                        .text_base()
                        .text_color(muted)
                        .child("To access the application it is required to set at least 1 domain"),
                )
                .when(can_create, |el| {
                    el.child(div().flex().flex_wrap().gap_4().child(self.add_button("add-domain-empty", cx)))
                })
                .into_any_element(),
            Some(_) if self.view_mode == ViewMode::Table => self.table_view(cx).into_any_element(),
            Some(list) => {
                // `grid grid-cols-1 gap-4 xl:grid-cols-2 min-h-[40vh]`
                let cols = if f32::from(viewport.width) >= 1280. { 2 } else { 1 };
                let cards: Vec<Div> = list.iter().enumerate().map(|(ix, d)| self.domain_card(ix, d, cx)).collect();
                let mut rows = Vec::new();
                let mut cards = cards.into_iter().peekable();
                while cards.peek().is_some() {
                    let row: Vec<Div> = cards.by_ref().take(cols).map(|c| div().flex_1().min_w_0().child(c)).collect();
                    let missing = cols - row.len();
                    rows.push(
                        div()
                            .flex()
                            .items_start()
                            .gap_4()
                            .children(row)
                            .when(missing > 0, |el| el.child(div().flex_1().min_w_0())),
                    );
                }
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .w_full()
                    .min_h(viewport.height * 0.4)
                    .children(rows)
                    .into_any_element()
            }
        };

        // `<div className="flex w-full flex-col gap-5"><Card className="bg-background">`
        div().flex().flex_col().gap_5().w_full().child(
            card()
                .bg(color::background())
                .child(
                    card_header()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_4()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(card_title("Domains").text_xl())
                                .child(description("Domains are used to access to the application")),
                        )
                        .children(header_buttons),
                )
                .when(self.domain_type == DomainType::Compose && has_domains, |el| {
                    el.child(div().px_6().pb_4().child(compose_redeploy_alert()))
                })
                .child(card_content().flex().w_full().gap_4().child(body)),
        )
    }
}
