//! ≈ `components/dashboard/home/show-home.tsx` (`ShowHome`).
//!
//! Mesmas queries (`user.get`, `project.homeStats`, `user.getPermissions`,
//! `deployment.allCentralized` cada 10 s), mesmos cálculos e mesmas clases.
//! Os breakpoints de Tailwind (`sm` 640, `md` 768, `lg` 1024) aplícanse sobre o
//! ancho da ventá, igual que no navegador.

use std::time::Duration;

use chrono::Utc;
use dokploy_api::routers::{deployment, project};
use dokploy_api::schema::deployment::DeployedService;
use dokploy_api::schema::{Deployment, HomeStats, ServiceKind, Status};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};
use crate::router::{self, Route};
use crate::utils::api;
use crate::utils::date::format_distance_to_now;
use crate::utils::session::{self, Session};

const SM: f32 = 640.;
const MD: f32 = 768.;
const LG: f32 = 1024.;

pub struct ShowHome {
    home_stats: Option<HomeStats>,
    deployments: Option<Vec<Deployment>>,
    _session: Subscription,
    _stats: Task<()>,
    _deployments: Task<()>,
}

impl ShowHome {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let session = session::session(cx);

        let stats = api::call(cx, |c| async move { project::home_stats(&c).await });
        let stats = cx.spawn(async move |this, cx| {
            if let Ok(stats) = stats.await {
                this.update(cx, |this, cx| {
                    this.home_stats = Some(stats);
                    cx.notify();
                })
                .ok();
            }
        });

        // `useQuery(deployment.allCentralized, { enabled: canReadDeployments, refetchInterval: 10000 })`
        let deployments = cx.spawn(async move |this, cx| {
            loop {
                let request = this.update(cx, |_, cx| {
                    let can_read = session::session(cx).read(cx).permissions.can("deployment", "read");
                    can_read.then(|| api::call(cx, |c| async move { deployment::all_centralized(&c).await }))
                });
                let Ok(request) = request else { break };
                if let Some(request) = request
                    && let Ok(list) = request.await
                {
                    let alive = this.update(cx, |this, cx| {
                        this.deployments = Some(list);
                        cx.notify();
                    });
                    if alive.is_err() {
                        break;
                    }
                }
                // Mentres non hai permisos cargados, reintenta axiña.
                let wait = if request_was_enabled(&this, cx) { 10 } else { 1 };
                cx.background_executor().timer(Duration::from_secs(wait)).await;
            }
        });

        Self {
            home_stats: None,
            deployments: None,
            _session: cx.observe(&session, |_, _, cx| cx.notify()),
            _stats: stats,
            _deployments: deployments,
        }
    }
}

fn request_was_enabled(this: &WeakEntity<ShowHome>, cx: &mut AsyncApp) -> bool {
    this.update(cx, |_, cx| session::session(cx).read(cx).permissions.can("deployment", "read"))
        .unwrap_or(false)
}

/// `getServiceInfo(d)`
struct ServiceInfo {
    name: String,
    environment: String,
    project_name: String,
    server_name: String,
    route: Route,
}

fn service_info(d: &Deployment) -> Option<ServiceInfo> {
    let server_name = d
        .server
        .as_ref()
        .or(d.application.as_ref().and_then(|a| a.server.as_ref()))
        .or(d.compose.as_ref().and_then(|c| c.server.as_ref()))
        .map_or("Dokploy".to_string(), |s| s.name.clone());

    let from = |svc: &DeployedService, kind: ServiceKind| {
        let env = svc.environment.as_ref()?;
        let project = env.project.as_ref()?;
        Some(ServiceInfo {
            name: svc.name.clone(),
            environment: env.name.clone(),
            project_name: project.name.clone(),
            server_name: server_name.clone(),
            route: Route::Service {
                project_id: project.project_id.clone(),
                environment_id: env.environment_id.clone(),
                kind,
                service_id: svc.id.clone(),
                tab: None,
            },
        })
    };
    d.application
        .as_ref()
        .and_then(|a| from(a, ServiceKind::Application))
        .or_else(|| d.compose.as_ref().and_then(|c| from(c, ServiceKind::Compose)))
}

/// `deployStats`: despregues dos últimos 7 días e variación respecto aos 7 anteriores.
fn deploy_stats(deployments: &[Deployment]) -> (String, String) {
    let now = Utc::now();
    let week = chrono::Duration::days(7);
    let (last_start, prev_start) = (now - week, now - week - week);
    let last = deployments.iter().filter(|d| d.created_at >= last_start).count();
    let prev = deployments
        .iter()
        .filter(|d| d.created_at < last_start && d.created_at >= prev_start)
        .count();
    let delta = if prev > 0 {
        let pct = (((last as f64 - prev as f64) / prev as f64) * 100.).round() as i64;
        format!("{}{pct}% vs prev 7d", if pct >= 0 { "+" } else { "" })
    } else if last > 0 {
        "no prior data".to_string()
    } else {
        "no activity yet".to_string()
    };
    (last.to_string(), delta)
}

/// `statusDotClass`
fn status_dot(status: Status) -> Hsla {
    match status {
        Status::Done => color::emerald_500(),
        Status::Running => color::amber_500(),
        Status::Error => color::red_500(),
        Status::Idle | Status::Unknown => color::alpha(color::muted_foreground(), 0.4),
    }
}

fn status_label(status: Status) -> &'static str {
    match status {
        Status::Done => "done",
        Status::Running => "running",
        Status::Error => "error",
        Status::Idle | Status::Unknown => "idle",
    }
}

fn dot(color: Hsla) -> Div {
    div().flex_shrink_0().size_2().rounded_full().bg(color)
}

/// `rounded-xl border bg-background p-5 min-h-[140px]`
fn card_shell() -> Div {
    div()
        .flex()
        .flex_col()
        .h_full()
        .min_h(px(140.))
        .p_5()
        .rounded(radius::xl())
        .border_1()
        .border_color(color::border())
        .bg(color::background())
}

/// `text-xs uppercase tracking-wider text-muted-foreground`
fn card_label(label: &str) -> Div {
    div()
        .text_xs()
        .text_color(color::muted_foreground())
        .child(label.to_uppercase())
}

/// `StatCard`
fn stat_card(id: &'static str, label: &str, value: String, delta: Option<String>, to: Option<Route>) -> AnyElement {
    let body = card_shell()
        .justify_between()
        .child(card_label(label))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_3xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(value),
                )
                .when_some(delta, |el, delta| {
                    el.child(div().text_xs().text_color(color::muted_foreground()).child(delta))
                }),
        );
    match to {
        Some(route) => body
            .id(id)
            .cursor_pointer()
            .hover(|s| s.bg(color::alpha(color::muted(), 0.4)))
            .on_click(move |_, window, cx| router::navigate(route.clone(), window, cx))
            .into_any_element(),
        None => body.into_any_element(),
    }
}

/// `StatusListCard`
fn status_list_card(label: &str, items: [(Hsla, &'static str, u32); 3]) -> AnyElement {
    card_shell()
        .gap_3()
        .child(card_label(label))
        .child(div().flex().flex_col().gap_1p5().children(items.map(|(c, label, count)| {
            div()
                .flex()
                .items_center()
                .gap_2p5()
                .text_sm()
                .child(dot(c))
                .child(
                    div()
                        .w_8()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(count.to_string()),
                )
                .child(div().text_color(color::muted_foreground()).child(label))
        })))
        .into_any_element()
}

/// Estado baleiro da lista (`min-h-[400px] ... <SquareStack className="size-8 opacity-40" />`).
fn empty_state(text: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        .min_h(px(400.))
        .p_10()
        .text_sm()
        .text_color(color::muted_foreground())
        .child(
            icon(Lucide::SquareStack)
                .size_8()
                .text_color(color::alpha(color::muted_foreground(), 0.4)),
        )
        .child(text)
}

impl ShowHome {
    fn recent_deployments(&self, session: &Session, viewport: f32) -> AnyElement {
        let can_read_deployments = session.permissions.can("deployment", "read");
        let can_read_logs = session.permissions.can("logs", "read");

        // `[...deployments].sort(createdAt desc).slice(0, 10)`
        let mut recent: Vec<&Deployment> = self.deployments.iter().flatten().collect();
        recent.sort_by_key(|d| std::cmp::Reverse(d.created_at));
        recent.truncate(10);

        let body = if !can_read_deployments {
            empty_state("You do not have permission to view deployments.").into_any_element()
        } else if recent.is_empty() {
            empty_state("No deployments yet.").into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .children(recent.into_iter().enumerate().filter_map(|(i, d)| {
                    let info = service_info(d)?;
                    let status = d.status();
                    let route = info.route.clone();
                    let logs_route = match &info.route {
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
                            tab: Some("logs".into()),
                        },
                        other => other.clone(),
                    };
                    Some(
                        div()
                            .id(("deployment", i))
                            .flex()
                            .items_center()
                            .when(i > 0, |el| el.border_t_1().border_color(color::border()))
                            .hover(|s| s.bg(color::alpha(color::muted(), 0.4)))
                            .child(
                                div()
                                    .id(("deployment-link", i))
                                    .flex()
                                    .flex_1()
                                    .min_w_0()
                                    .items_center()
                                    .gap_4()
                                    .py_4()
                                    .pl_5()
                                    .when(!can_read_logs, |el| el.pr_5())
                                    .cursor_pointer()
                                    .on_click(move |_, window, cx| router::navigate(route.clone(), window, cx))
                                    .child(dot(status_dot(status)))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .flex_1()
                                            .min_w_0()
                                            .child(div().text_sm().truncate().child(info.name))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(color::muted_foreground())
                                                    .truncate()
                                                    .child(format!("{} · {}", info.project_name, info.environment)),
                                            ),
                                    )
                                    .when(viewport >= LG, |el| {
                                        el.child(
                                            div()
                                                .flex()
                                                .w(px(144.)) // w-36
                                                .items_center()
                                                .justify_end()
                                                .gap_1p5()
                                                .text_xs()
                                                .text_color(color::muted_foreground())
                                                .child(icon(Lucide::Server).size_3())
                                                .child(div().truncate().child(info.server_name)),
                                        )
                                    })
                                    .when(viewport >= SM, |el| {
                                        el.child(
                                            div()
                                                .w_20()
                                                .text_right()
                                                .text_xs()
                                                .text_color(color::muted_foreground())
                                                .child(status_label(status)),
                                        )
                                    })
                                    .when(viewport >= MD, |el| {
                                        el.child(
                                            div()
                                                .w_24()
                                                .text_right()
                                                .text_xs()
                                                .text_color(color::muted_foreground())
                                                .child(format_distance_to_now(d.created_at)),
                                        )
                                    }),
                            )
                            .when(can_read_logs, |el| {
                                el.child(
                                    div()
                                        .id(("deployment-logs", i))
                                        .py_4()
                                        .pl_4()
                                        .pr_5()
                                        .text_xs()
                                        .text_color(color::muted_foreground())
                                        .cursor_pointer()
                                        .hover(|s| s.text_color(color::foreground()))
                                        .on_click(move |_, window, cx| {
                                            router::navigate(logs_route.clone(), window, cx)
                                        })
                                        .child("logs →"),
                                )
                            }),
                    )
                }))
                .into_any_element()
        };

        div()
            .rounded(radius::xl())
            .border_1()
            .border_color(color::border())
            .bg(color::background())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_5()
                    .py_4()
                    .border_b_1()
                    .border_color(color::border())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(icon(Lucide::SquareStack).text_color(color::muted_foreground()))
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Recent deployments")),
                    )
                    .when(can_read_deployments, |el| {
                        el.child(
                            div()
                                .id("view-all")
                                .text_xs()
                                .text_color(color::muted_foreground())
                                .cursor_pointer()
                                .hover(|s| s.text_color(color::foreground()))
                                // `to="/dashboard/overview" search={{ tab: "deployments" }}`
                                .on_click(|_, window, cx| {
                                    let route = Route::Overview {
                                        tab: Some("deployments".into()),
                                        subtab: None,
                                    };
                                    router::navigate(route, window, cx)
                                })
                                .child("view all →"),
                        )
                    }),
            )
            .child(body)
            .into_any_element()
    }
}

impl Render for ShowHome {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let session = session::session(cx).read(cx);
        let viewport = window.viewport_size();
        let width = f32::from(viewport.width);

        let first_name = session
            .auth
            .as_ref()
            .and_then(|a| a.user.first_name.as_deref())
            .map(str::trim)
            .filter(|n| !n.is_empty());
        let totals = self.home_stats.clone().unwrap_or_default();
        let (deploys, deploys_delta) = deploy_stats(self.deployments.as_deref().unwrap_or_default());

        let cards = vec![
            stat_card(
                "stat-projects",
                "Projects",
                totals.projects.to_string(),
                Some(format!(
                    "{} {}",
                    totals.environments,
                    if totals.environments == 1 { "environment" } else { "environments" }
                )),
                Some(Route::Projects),
            ),
            stat_card(
                "stat-services",
                "Services",
                totals.services.to_string(),
                Some(format!(
                    "{} apps · {} compose · {} db",
                    totals.applications, totals.compose, totals.databases
                )),
                None,
            ),
            stat_card("stat-deploys", "Deploys / 7d", deploys, Some(deploys_delta), None),
            status_list_card(
                "Status",
                [
                    (color::emerald_500(), "running", totals.status.running),
                    (color::red_500(), "errored", totals.status.error),
                    (color::alpha(color::muted_foreground(), 0.4), "idle", totals.status.idle),
                ],
            ),
        ];

        // `grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4`
        let cols = if width >= LG { 4 } else if width >= SM { 2 } else { 1 };
        let mut rows = Vec::new();
        let mut cards = cards.into_iter().peekable();
        while cards.peek().is_some() {
            let row: Vec<AnyElement> = cards
                .by_ref()
                .take(cols)
                .map(|card| div().flex_1().min_w_0().child(card).into_any_element())
                .collect();
            rows.push(div().flex().gap_4().children(row));
        }

        let title = div()
            .text_3xl()
            .font_weight(FontWeight::SEMIBOLD)
            .child(match first_name {
                Some(name) => format!("Welcome back, {name}"),
                None => "Welcome back".to_string(),
            });
        let go_to_projects = Button::new("go-to-projects")
            .variant(Variant::Secondary)
            .on_click(|_, window, cx| router::navigate(Route::Projects, window, cx))
            .child("Go to projects")
            .child(icon(Lucide::ArrowRight));

        div().w_full().child(
            // `<Card className="h-full bg-sidebar p-2.5 rounded-xl min-h-[85vh]">`
            div()
                .flex()
                .flex_col()
                .min_h(viewport.height * 0.85)
                .p_2p5()
                .rounded(radius::xl())
                .bg(color::sidebar())
                .border_1()
                .border_color(color::alpha(color::foreground(), 0.1))
                .text_sm()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .gap_6()
                        .p_6()
                        .rounded(radius::xl())
                        .bg(color::background())
                        .shadow_md()
                        .child(
                            div()
                                .flex()
                                .gap_6()
                                .when(width >= SM, |el| el.flex_row().items_end().justify_between())
                                .when(width < SM, |el| el.flex_col())
                                .child(title)
                                .child(go_to_projects),
                        )
                        .child(div().flex().flex_col().gap_4().children(rows))
                        .child(self.recent_deployments(session, width)),
                ),
        )
    }
}
