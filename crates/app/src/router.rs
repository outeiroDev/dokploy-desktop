//! Rutas da app ≈ `apps/dokploy/src/routeTree.gen.ts` + `router.tsx`.
//!
//! Cada variante corresponde a un ficheiro de `apps/dokploy/src/routes/` e `path()`
//! devolve exactamente a mesma URL que usa Dokploy, así podemos abrir calquera
//! pantalla na web e aceptar deep links (`Route::parse`).
//!
//! Fóra de alcance: as rutas de auth (`/`, `/register`, `/invitation`, `/reset-password`...),
//! porque a app autentícase con API key, e `/swagger`.

use dokploy_api::schema::ServiceKind;
use gpui_kit::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    Home,
    Projects,
    /// `?tab=services|backups|domains|deployments` e `?subtab=deployments|queue`.
    Overview {
        tab: Option<String>,
        subtab: Option<String>,
    },
    Monitoring,
    Schedules,
    Sandboxes,
    Sandbox { sandbox_id: String },
    Traefik,
    /// `/dashboard/docker?tab=&subtab=&serverId=`
    Docker {
        tab: Option<String>,
        subtab: Option<String>,
        server_id: Option<String>,
    },
    Requests,
    Environment {
        project_id: String,
        environment_id: String,
    },
    Service {
        project_id: String,
        environment_id: String,
        kind: ServiceKind,
        service_id: String,
        /// `?tab=` (pestana inicial: `logs`, `deployments`...).
        tab: Option<String>,
    },
    Settings(Settings),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Settings {
    Server,
    Profile,
    Sessions,
    Servers,
    Deployments,
    Users,
    AuditLogs,
    SshKeys,
    Ai,
    Tags,
    GitProviders,
    Registry,
    LogsAndMetrics,
    Secrets,
    Dns,
    DnsProvider { dns_provider_id: String },
    DnsZone { dns_provider_id: String, zone_id: String },
    Destinations,
    Certificates,
    Notifications,
    Billing,
    Invoices,
    CloudServers,
    License,
    Sso,
    Whitelabeling,
}

/// Rutas de `/dashboard/<slug>` sen parámetros: (ruta, slug, título).
const DASHBOARD: &[(Route, &str, &str)] = &[
    (Route::Home, "home", "Home"),
    (Route::Projects, "projects", "Projects"),
    (Route::OVERVIEW, "overview", "Overview"),
    (Route::Monitoring, "monitoring", "Monitoring"),
    (Route::Schedules, "schedules", "Schedules"),
    (Route::Sandboxes, "sandboxes", "Sandboxes"),
    (Route::Traefik, "traefik", "Traefik File System"),
    (Route::DOCKER, "docker", "Docker"),
    (Route::Requests, "requests", "Requests"),
];

/// Rutas de `/dashboard/settings/<slug>` sen parámetros: (ruta, slug, título).
const SETTINGS: &[(Settings, &str, &str)] = &[
    (Settings::Server, "server", "Web Server"),
    (Settings::Profile, "profile", "Profile"),
    (Settings::Sessions, "sessions", "Sessions"),
    (Settings::Servers, "servers", "Remote Servers"),
    (Settings::Deployments, "deployments", "Deployments"),
    (Settings::Users, "users", "Users"),
    (Settings::AuditLogs, "audit-logs", "Audit Logs"),
    (Settings::SshKeys, "ssh-keys", "SSH Keys"),
    (Settings::Ai, "ai", "AI"),
    (Settings::Tags, "tags", "Tags"),
    (Settings::GitProviders, "git-providers", "Git"),
    (Settings::Registry, "registry", "Registry"),
    (Settings::LogsAndMetrics, "logs-and-metrics", "Logs & Metrics"),
    (Settings::Secrets, "secrets", "Secrets"),
    (Settings::Dns, "dns", "DNS Providers"),
    (Settings::Destinations, "destinations", "S3 Destinations"),
    (Settings::Certificates, "certificates", "Certificates"),
    (Settings::Notifications, "notifications", "Notifications"),
    (Settings::Billing, "billing", "Billing"),
    (Settings::Invoices, "invoices", "Invoices"),
    (Settings::CloudServers, "cloud-servers", "Cloud Servers"),
    (Settings::License, "license", "License"),
    (Settings::Sso, "sso", "SSO"),
    (Settings::Whitelabeling, "whitelabeling", "Whitelabeling"),
];

impl Route {
    /// `/dashboard/overview` sen search params.
    pub const OVERVIEW: Route = Route::Overview {
        tab: None,
        subtab: None,
    };

    /// `/dashboard/docker` sen parámetros (a entrada do menú).
    pub const DOCKER: Route = Route::Docker {
        tab: None,
        subtab: None,
        server_id: None,
    };

    /// URL equivalente no panel web de Dokploy.
    pub fn path(&self) -> String {
        match self {
            Self::Overview { tab, subtab } => {
                let query: Vec<String> = [("tab", tab), ("subtab", subtab)]
                    .into_iter()
                    .filter_map(|(k, v)| v.as_ref().map(|v| format!("{k}={v}")))
                    .collect();
                if query.is_empty() {
                    "/dashboard/overview".to_string()
                } else {
                    format!("/dashboard/overview?{}", query.join("&"))
                }
            }
            Self::Docker {
                tab,
                subtab,
                server_id,
            } if *self != Self::DOCKER => {
                let query: Vec<String> = [("tab", tab), ("subtab", subtab), ("serverId", server_id)]
                    .into_iter()
                    .filter_map(|(k, v)| v.as_ref().map(|v| format!("{k}={v}")))
                    .collect();
                format!("/dashboard/docker?{}", query.join("&"))
            }
            Self::Sandbox { sandbox_id } => format!("/dashboard/sandboxes/{sandbox_id}"),
            Self::Environment {
                project_id,
                environment_id,
            } => format!("/dashboard/project/{project_id}/environment/{environment_id}"),
            Self::Service {
                project_id,
                environment_id,
                kind,
                service_id,
                tab,
            } => format!(
                "/dashboard/project/{project_id}/environment/{environment_id}/services/{}/{service_id}{}",
                kind.router(),
                tab.as_ref().map(|t| format!("?tab={t}")).unwrap_or_default()
            ),
            Self::Settings(Settings::DnsProvider { dns_provider_id }) => {
                format!("/dashboard/settings/dns/{dns_provider_id}")
            }
            Self::Settings(Settings::DnsZone {
                dns_provider_id,
                zone_id,
            }) => format!("/dashboard/settings/dns/{dns_provider_id}/{zone_id}"),
            Self::Settings(s) => {
                let (_, slug, _) = SETTINGS.iter().find(|(r, ..)| r == s).expect("settings sen slug");
                format!("/dashboard/settings/{slug}")
            }
            route => {
                let (_, slug, _) = DASHBOARD.iter().find(|(r, ..)| r == route).expect("ruta sen slug");
                format!("/dashboard/{slug}")
            }
        }
    }

    /// Inverso de `path()`. Inclúe as redireccións de Dokploy
    /// (`/dashboard/deployments` → Overview, `/dashboard/swarm|networks` → Docker).
    pub fn parse(path: &str) -> Option<Self> {
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        let path = path.split('#').next()?.trim_end_matches('/');
        let param = |name: &str| {
            query
                .split('&')
                .find_map(|kv| kv.strip_prefix(name)?.strip_prefix('='))
                .map(str::to_string)
        };
        let tab = param("tab");
        let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        let route = match segments.as_slice() {
            [] | ["dashboard"] => Self::Home,
            // `redirect({ to: "/dashboard/overview", search: { tab: "deployments", subtab? } })`
            ["dashboard", "deployments"] => Self::Overview {
                subtab: (tab.as_deref() == Some("queue")).then(|| "queue".to_string()),
                tab: Some("deployments".to_string()),
            },
            ["dashboard", "overview"] => Self::Overview {
                tab,
                subtab: param("subtab"),
            },
            // `swarm.tsx` / `networks.tsx` redirixen á súa pestana de Docker.
            ["dashboard", which @ ("swarm" | "networks")] => Self::Docker {
                tab: Some(which.to_string()),
                subtab: None,
                server_id: param("serverId"),
            },
            ["dashboard", "docker"] => Self::Docker {
                tab,
                subtab: param("subtab"),
                server_id: param("serverId"),
            },
            ["dashboard", "sandboxes", id] => Self::Sandbox {
                sandbox_id: id.to_string(),
            },
            ["dashboard", "project", p, "environment", e] => Self::Environment {
                project_id: p.to_string(),
                environment_id: e.to_string(),
            },
            ["dashboard", "project", p, "environment", e, "services", kind, id] => Self::Service {
                project_id: p.to_string(),
                environment_id: e.to_string(),
                kind: ServiceKind::from_router(kind)?,
                service_id: id.to_string(),
                tab,
            },
            ["dashboard", "settings", "dns", provider] => Self::Settings(Settings::DnsProvider {
                dns_provider_id: provider.to_string(),
            }),
            ["dashboard", "settings", "dns", provider, zone] => Self::Settings(Settings::DnsZone {
                dns_provider_id: provider.to_string(),
                zone_id: zone.to_string(),
            }),
            ["dashboard", "settings", slug] => {
                Self::Settings(SETTINGS.iter().find(|(_, s, _)| s == slug)?.0.clone())
            }
            ["dashboard", slug] => DASHBOARD.iter().find(|(_, s, _)| s == slug)?.0.clone(),
            _ => return None,
        };
        Some(route)
    }

    pub fn title(&self) -> SharedString {
        match self {
            Self::Sandbox { .. } => "Sandbox".into(),
            Self::Overview { .. } => "Overview".into(),
            Self::Docker { .. } => "Docker".into(),
            Self::Environment { .. } => "Environment".into(),
            Self::Service { kind, .. } => kind.label().into(),
            Self::Settings(Settings::DnsProvider { .. }) => "DNS Provider".into(),
            Self::Settings(Settings::DnsZone { .. }) => "DNS Zone".into(),
            Self::Settings(s) => SETTINGS.iter().find(|(r, ..)| r == s).map_or("", |t| t.2).into(),
            route => DASHBOARD.iter().find(|(r, ..)| r == route).map_or("", |t| t.2).into(),
        }
    }

    /// Entrada do menú lateral que se marca como activa nesta ruta.
    pub fn menu_entry(&self) -> Route {
        match self {
            Self::Sandbox { .. } => Self::Sandboxes,
            Self::Overview { .. } => Self::OVERVIEW,
            Self::Docker { .. } => Self::DOCKER,
            Self::Environment { .. } | Self::Service { .. } => Self::Projects,
            Self::Settings(Settings::DnsProvider { .. } | Settings::DnsZone { .. }) => {
                Self::Settings(Settings::Dns)
            }
            route => route.clone(),
        }
    }

    /// O layout pinta a cabeceira só fóra de proxectos
    /// (`!pathname.includes("/dashboard/project")`, que tamén colle `/dashboard/projects`).
    pub fn has_layout_header(&self) -> bool {
        !self.path().contains("/dashboard/project")
    }
}

/// Estado da ventá: ruta actual, páxina montada e estado do menú lateral.
pub struct Router {
    current: Route,
    page: AnyView,
    /// `SidebarProvider open` (en Dokploy gárdase nunha cookie).
    pub sidebar_open: bool,
    pub time_badge: Entity<crate::components::ui::time_badge::TimeBadge>,
    _session: Subscription,
    /// Último título posto na ventá (`head: pageTitle(...)` de cada ruta).
    window_title: SharedString,
}

struct GlobalRouter(Entity<Router>);

impl Global for GlobalRouter {}

impl Router {
    pub fn new(initial: Route, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let page = crate::routes::build(&initial, window, cx);
        let session = crate::utils::session::session(cx);
        Self {
            current: initial,
            page,
            sidebar_open: true,
            time_badge: cx.new(crate::components::ui::time_badge::TimeBadge::new),
            _session: cx.observe(&session, |_, _, cx| cx.notify()),
            window_title: SharedString::default(),
        }
    }

    pub fn current(&self) -> &Route {
        &self.current
    }

    pub fn page(&self) -> AnyView {
        self.page.clone()
    }

    pub fn push(&mut self, route: Route, window: &mut Window, cx: &mut Context<Self>) {
        if route == self.current {
            return;
        }
        self.page = crate::routes::build(&route, window, cx);
        self.current = route;
        cx.notify();
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_open = !self.sidebar_open;
        cx.notify();
    }
}

/// Rexistra o router da ventá para que `navigate` o atope.
pub fn set_global(router: Entity<Router>, cx: &mut App) {
    cx.set_global(GlobalRouter(router));
}

fn global(cx: &App) -> Entity<Router> {
    cx.global::<GlobalRouter>().0.clone()
}

/// `SidebarTrigger`: abre/pecha o menú lateral.
pub fn toggle_sidebar(cx: &mut App) {
    global(cx).update(cx, |router, cx| router.toggle_sidebar(cx));
}

/// `group-data-[collapsible=icon]`: o menú está en modo iconas.
pub fn sidebar_collapsed(cx: &App) -> bool {
    !global(cx).read(cx).sidebar_open
}

/// A `TimeBadge` compartida (unha soa petición á hora do servidor).
pub fn time_badge(cx: &App) -> Entity<crate::components::ui::time_badge::TimeBadge> {
    global(cx).read(cx).time_badge.clone()
}

/// Navega dende calquera handler (`on_click`, etc.).
pub fn navigate(route: Route, window: &mut Window, cx: &mut App) {
    global(cx).update(cx, |router, cx| router.push(route, window, cx));
}

impl Render for Router {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // `pageTitle`: "<title> | Dokploy" (o título da pestana do navegador).
        let title: SharedString = format!("{} | Dokploy", self.current.title()).into();
        if title != self.window_title {
            window.set_window_title(&title);
            self.window_title = title;
        }
        crate::routes::dashboard::route::layout(self, window, cx)
    }
}

#[cfg(test)]
mod tests {
    // Sen `use super::*`: traería a macro `test` de GPUI (vía `gpui_kit::*`).
    use super::{DASHBOARD, Route, SETTINGS, ServiceKind, Settings};

    fn every_route() -> Vec<Route> {
        let mut routes: Vec<Route> = DASHBOARD.iter().map(|(r, ..)| r.clone()).collect();
        routes.extend(SETTINGS.iter().map(|(s, ..)| Route::Settings(s.clone())));
        routes.push(Route::Docker {
            tab: Some("swarm".into()),
            subtab: Some("nodes".into()),
            server_id: Some("srv".into()),
        });
        routes.push(Route::Sandbox { sandbox_id: "s1".into() });
        routes.push(Route::Overview {
            tab: Some("deployments".into()),
            subtab: Some("queue".into()),
        });
        routes.push(Route::Overview {
            tab: Some("domains".into()),
            subtab: None,
        });
        routes.push(Route::Environment {
            project_id: "p1".into(),
            environment_id: "e1".into(),
        });
        routes.extend(ServiceKind::ALL.map(|kind| Route::Service {
            project_id: "p1".into(),
            environment_id: "e1".into(),
            kind,
            service_id: "x1".into(),
            tab: None,
        }));
        routes.push(Route::Service {
            project_id: "p1".into(),
            environment_id: "e1".into(),
            kind: ServiceKind::Application,
            service_id: "a1".into(),
            tab: Some("logs".into()),
        });
        routes.push(Route::Settings(Settings::DnsProvider {
            dns_provider_id: "d1".into(),
        }));
        routes.push(Route::Settings(Settings::DnsZone {
            dns_provider_id: "d1".into(),
            zone_id: "z1".into(),
        }));
        routes
    }

    #[test]
    fn path_roundtrip() {
        for route in every_route() {
            assert_eq!(Route::parse(&route.path()), Some(route.clone()), "{}", route.path());
            assert!(!route.title().is_empty(), "{route:?} sen título");
        }
    }

    #[test]
    fn dokploy_redirects() {
        assert_eq!(
            Route::parse("/dashboard/deployments?tab=queue"),
            Some(Route::Overview {
                tab: Some("deployments".into()),
                subtab: Some("queue".into())
            })
        );
        assert_eq!(
            Route::parse("/dashboard/deployments"),
            Some(Route::Overview {
                tab: Some("deployments".into()),
                subtab: None
            })
        );
        let docker = |tab: &str, server: Option<&str>| Route::Docker {
            tab: Some(tab.into()),
            subtab: None,
            server_id: server.map(Into::into),
        };
        assert_eq!(Route::parse("/dashboard/swarm"), Some(docker("swarm", None)));
        assert_eq!(Route::parse("/dashboard/networks?serverId=s1"), Some(docker("networks", Some("s1"))));
        assert_eq!(Route::parse("/dashboard/docker"), Some(Route::DOCKER));
        assert_eq!(Route::parse("/dashboard/nope"), None);
    }
}
