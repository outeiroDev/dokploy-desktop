//! ≈ `apps/dokploy/src/components/layouts/side.tsx`: o `MENU` e o `Sidebar`
//! (`collapsible="icon" variant="floating"`, `--sidebar-width: 19.5rem`).
//!
//! Pendente: os popovers do selector de organización, das invitacións (campá)
//! e da conta (`UserNav`), e o diálogo de actualización.

use std::sync::{Arc, LazyLock};

use dokploy_api::schema::{Member, Permissions};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::layouts::{update_server, user_nav};
use crate::components::ui::badge;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};
use crate::router::{self, Route, Settings};
use crate::utils::session::{Session, image_from_bytes};

/// `--sidebar-width: 19.5rem`
pub fn width() -> Pixels {
    px(312.)
}

/// `calc(var(--sidebar-width-icon) + spacing(4) + 2px)`
pub fn width_collapsed() -> Pixels {
    px(48. + 16. + 2.)
}

/// O que reciben os `isEnabled` do `MENU`.
pub struct EnabledOpts<'a> {
    pub auth: Option<&'a Member>,
    pub permissions: &'a Permissions,
    pub is_cloud: bool,
}

pub struct NavItem {
    pub title: &'static str,
    pub route: fn() -> Route,
    pub icon: Lucide,
    pub is_enabled: fn(&EnabledOpts) -> bool,
}

pub struct ExternalLink {
    pub name: &'static str,
    pub url: &'static str,
    pub icon: Lucide,
}

pub struct Menu {
    pub home: &'static [NavItem],
    pub settings: &'static [NavItem],
    pub help: &'static [ExternalLink],
}

fn always(_: &EnabledOpts) -> bool {
    true
}

fn is_owner(o: &EnabledOpts) -> bool {
    o.auth.is_some_and(|a| a.role == "owner")
}

macro_rules! nav {
    ($title:literal, $route:expr, $icon:ident) => {
        nav!($title, $route, $icon, always)
    };
    ($title:literal, $route:expr, $icon:ident, $enabled:expr) => {
        NavItem {
            title: $title,
            route: || $route,
            icon: Lucide::$icon,
            is_enabled: $enabled,
        }
    };
}

pub const MENU: Menu = Menu {
    home: &[
        nav!("Home", Route::Home, House),
        nav!("Projects", Route::Projects, Folder),
        nav!("Overview", Route::OVERVIEW, LayoutGrid, |o| o.permissions.can("service", "read")),
        nav!("Monitoring", Route::Monitoring, ChartBarBig, |o| !o.is_cloud
            && o.permissions.can("monitoring", "read")
            && o.permissions.can("docker", "read")),
        nav!("Schedules", Route::Schedules, Clock, |o| o.permissions.can("organization", "update")),
        nav!("Sandboxes", Route::Sandboxes, Box, |o| o.permissions.can("sandbox", "read")),
        nav!("Traefik File System", Route::Traefik, GalleryVerticalEnd, |o| o
            .permissions
            .can("traefikFiles", "read")),
        nav!("Docker", Route::DOCKER, Blocks, |o| o.permissions.can("docker", "read")),
        nav!("Requests", Route::Requests, Forward, |o| o.permissions.can("docker", "read")
            && !o.is_cloud),
    ],
    settings: &[
        nav!("Web Server", Route::Settings(Settings::Server), Activity, |o| o
            .permissions
            .can("organization", "update")
            && !o.is_cloud),
        nav!("Profile", Route::Settings(Settings::Profile), User),
        nav!("Sessions", Route::Settings(Settings::Sessions), Smartphone),
        nav!("Remote Servers", Route::Settings(Settings::Servers), Server, |o| o
            .permissions
            .can("server", "read")),
        nav!("Deployments", Route::Settings(Settings::Deployments), Boxes, |o| o
            .permissions
            .can("server", "read")
            && !o.is_cloud),
        nav!("Users", Route::Settings(Settings::Users), Users, |o| o.permissions.can("member", "read")),
        nav!("Audit Logs", Route::Settings(Settings::AuditLogs), ClipboardList, |o| o
            .permissions
            .can("auditLog", "read")),
        nav!("SSH Keys", Route::Settings(Settings::SshKeys), KeyRound, |o| o
            .permissions
            .can("sshKeys", "read")),
        nav!("AI", Route::Settings(Settings::Ai), Bot, |o| ["read", "create", "update", "delete"]
            .iter()
            .any(|a| o.permissions.can("ai", a))),
        nav!("Tags", Route::Settings(Settings::Tags), Tags, |o| o.permissions.can("tag", "read")),
        nav!("Git", Route::Settings(Settings::GitProviders), GitBranch, |o| o
            .permissions
            .can("gitProviders", "read")),
        nav!("Registry", Route::Settings(Settings::Registry), Package, |o| o
            .permissions
            .can("registry", "read")),
        nav!("Logs & Metrics", Route::Settings(Settings::LogsAndMetrics), ScrollText, |o| o
            .permissions
            .can("telemetryProvider", "read")),
        nav!("Secrets", Route::Settings(Settings::Secrets), Vault, |o| o
            .permissions
            .can("vaultProvider", "create")),
        nav!("DNS Providers", Route::Settings(Settings::Dns), Globe, |o| o
            .permissions
            .can("dnsProvider", "read")),
        nav!("S3 Destinations", Route::Settings(Settings::Destinations), HardDrive, |o| o
            .permissions
            .can("destination", "read")),
        nav!("Certificates", Route::Settings(Settings::Certificates), ShieldCheck, |o| o
            .permissions
            .can("certificate", "read")),
        nav!("Notifications", Route::Settings(Settings::Notifications), Bell, |o| o
            .permissions
            .can("notification", "read")),
        nav!("Billing", Route::Settings(Settings::Billing), CreditCard, |o| is_owner(o) && o.is_cloud),
        nav!("License", Route::Settings(Settings::License), Key, is_owner),
        nav!("SSO", Route::Settings(Settings::Sso), LogIn, |o| o.permissions.can("organization", "update")),
        nav!("Whitelabeling", Route::Settings(Settings::Whitelabeling), Palette, |o| is_owner(o)
            && !o.is_cloud),
    ],
    help: &[
        ExternalLink {
            name: "Documentation",
            url: "https://docs.dokploy.com/docs/core",
            icon: Lucide::Book,
        },
        ExternalLink {
            name: "Support",
            url: "https://discord.gg/2tBnJ3jDJc",
            icon: Lucide::CircleQuestionMark,
        },
    ],
};

/// `createMenuForAuthUser`: só as entradas habilitadas.
pub fn enabled<'a>(items: &'a [NavItem], session: &Session) -> impl Iterator<Item = &'a NavItem> {
    let opts = EnabledOpts {
        auth: session.auth.as_ref(),
        permissions: &session.permissions,
        is_cloud: session.is_cloud,
    };
    items.iter().filter(move |item| (item.is_enabled)(&opts))
}

/// `findActiveNavItem`: a entrada do menú da ruta actual (para as migas de pan).
pub fn active_item(current: &Route, session: &Session) -> Option<&'static NavItem> {
    let entry = current.menu_entry();
    enabled(MENU.home, session)
        .chain(enabled(MENU.settings, session))
        .find(|item| (item.route)() == entry)
}

/// Logo por defecto de Dokploy (`components/shared/logo.tsx`), con `fill-primary`.
pub fn dokploy_logo() -> Arc<Image> {
    static LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
        image_from_bytes(include_bytes!("../../../assets/dokploy-logo.svg").to_vec())
            .expect("logo svg")
    });
    LOGO.clone()
}

/// `<Sidebar collapsible="icon" variant="floating">`
pub fn sidebar(current: &Route, collapsed: bool, session: &Session) -> impl IntoElement {
    let active = current.menu_entry();

    let group = |label: &'static str, items: Vec<AnyElement>| {
        div()
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .p_2()
            .when(!collapsed, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .h_8()
                        .px_2()
                        .rounded(radius::md())
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color::alpha(color::sidebar_foreground(), 0.7))
                        .child(label),
                )
            })
            .child(div().flex().flex_col().w_full().min_w_0().gap_1().children(items))
    };

    let nav_items = |items: &'static [NavItem]| -> Vec<AnyElement> {
        enabled(items, session)
            .map(|item| {
                let route = (item.route)();
                let is_active = route == active;
                menu_button(SharedString::from(item.title), collapsed)
                    .when(is_active, |el| el.bg(color::border()))
                    .on_click(move |_, window, cx| router::navigate(route.clone(), window, cx))
                    .child(icon(item.icon).when(is_active, |i| i.text_color(color::primary())))
                    .when(!collapsed, |el| el.child(div().truncate().child(item.title)))
                    .into_any_element()
            })
            .collect()
    };

    let help_items: Vec<AnyElement> = MENU
        .help
        .iter()
        .map(|link| {
            menu_button(SharedString::from(link.name), false)
                .on_click(move |_, _, cx| cx.open_url(link.url))
                // `<span className="mr-2"><item.icon className="h-4 w-4" /></span>`
                .child(div().mr_2().child(icon(link.icon)))
                .child(div().truncate().child(link.name))
                .into_any_element()
        })
        .collect();

    div()
        .flex_shrink_0()
        .h_full()
        .w(if collapsed { width_collapsed() } else { width() })
        .p_2()
        .child(
            div()
                .flex()
                .flex_col()
                .size_full()
                .bg(color::sidebar())
                .text_color(color::sidebar_foreground())
                .rounded(radius::lg())
                .shadow_sm()
                .border_1()
                .border_color(color::sidebar_border())
                // SidebarHeader
                .child(div().flex().flex_col().gap_2().p_2().child(header(collapsed, session)))
                // SidebarContent
                .child(
                    div()
                        .id("sidebar-content")
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .gap_2()
                        .overflow_y_scroll()
                        .child(group("Home", nav_items(MENU.home)))
                        .child(group("Settings", nav_items(MENU.settings)))
                        .when(!collapsed, |el| el.child(group("Extra", help_items))),
                )
                // SidebarFooter
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .p_2()
                        .when(
                            !session.is_cloud
                                && session.permissions.can("organization", "update")
                                && session.update.update_available,
                            |el| el.child(update_server::button(collapsed)),
                        )
                        .child(user_nav::button(collapsed, session))
                        .when_some(session.version.clone().filter(|_| !collapsed), |el, v| {
                            el.child(
                                div()
                                    .w_full()
                                    .px_3()
                                    .text_center()
                                    .text_xs()
                                    .text_color(color::muted_foreground())
                                    .child(format!("Version {v}")),
                            )
                        }),
                ),
        )
}

/// `SidebarMenuButton` (size default): `h-8 p-2 gap-2 rounded-md text-sm hover:bg-sidebar-accent`.
pub fn menu_button(id: impl Into<ElementId>, collapsed: bool) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .gap_2()
        .h_8()
        .p_2()
        .when(collapsed, |el| el.w_8())
        .when(!collapsed, |el| el.w_full())
        .min_w_0()
        .overflow_hidden()
        .rounded(radius::md())
        .text_sm()
        .cursor_pointer()
        .hover(|s| s.bg(color::sidebar_accent()))
}

/// Cabeceira: logo + nome da organización (+ "Enterprise") e a campá de invitacións.
fn header(collapsed: bool, session: &Session) -> AnyElement {
    if session.loading_organization {
        return div()
            .flex()
            .items_center()
            .justify_center()
            .pt_4()
            .text_color(color::muted_foreground())
            .child(icon(Lucide::LoaderCircle))
            .into_any_element();
    }

    let logo_box = div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .size_6()
        .rounded(radius::sm())
        .border_1()
        .border_color(color::border())
        .child(
            img(session.logo.clone().unwrap_or_else(dokploy_logo))
                .when(collapsed, |i| i.size_4())
                .when(!collapsed, |i| i.size_5())
                .rounded(radius::sm())
                .object_fit(ObjectFit::Contain),
        );

    // `SidebarMenuButton size="lg" className="pl-1"`: h-12 p-2 pl-1.
    let org_button = div()
        .id("org-selector")
        .flex()
        .items_center()
        .gap_2()
        .rounded(radius::md())
        .cursor_pointer()
        .hover(|s| s.bg(color::sidebar_accent()))
        .when(collapsed, |el| el.size_8().p_1())
        .when(!collapsed, |el| el.h_12().p_2().pl_1().flex_1().min_w_0())
        .child(logo_box)
        .when(!collapsed, |el| {
            el.child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_1p5()
                    .child(
                        div()
                            .truncate()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(
                                session
                                    .organization
                                    .as_ref()
                                    .map_or("Select Organization".to_string(), |o| o.name.clone()),
                            ),
                    )
                    .when(session.have_valid_license, |el| el.child(badge::blue("Enterprise"))),
            )
            .child(div().ml_auto().flex_shrink_0().child(icon(Lucide::ChevronsUpDown)))
        });

    let bell = |size: Size| {
        Button::new("notifications")
            .variant(Variant::Ghost)
            .size(size)
            .child(icon(Lucide::Bell))
            .when(session.pending_invitations > 0, |el| {
                el.child(
                    div()
                        .absolute()
                        .top_0()
                        .right_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size_4()
                        .rounded_full()
                        .bg(color::blue_500())
                        .text_xs()
                        .text_color(white())
                        .child(session.pending_invitations.to_string()),
                )
            })
    };

    if collapsed {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .child(org_button)
            .child(bell(Size::IconXs))
            .into_any_element()
    } else {
        div()
            .flex()
            .items_center()
            .child(org_button)
            .child(div().ml_2().w_10().flex_shrink_0().child(bell(Size::Icon)))
            .into_any_element()
    }
}
