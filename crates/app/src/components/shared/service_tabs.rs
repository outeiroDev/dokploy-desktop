//! Esqueleto común das páxinas de servizo: cabeceira + pestanas.
//! Cada ruta de `routes/dashboard/project/services/` declara as súas pestanas
//! igual que o `<Tabs>` do seu `.tsx` en Dokploy.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _};
use gpui_kit::*;

use crate::components::shared::breadcrumb_sidebar::{BreadcrumbSidebar, Entry};
use crate::components::shared::placeholder::pending_from;
use crate::router::Route;
use crate::utils::api;

/// Unha pestana: `value` do `TabsTrigger` en Dokploy, título e carpetas de onde portala.
pub struct ServiceTab {
    pub value: &'static str,
    pub title: &'static str,
    pub port_from: &'static [&'static str],
}

pub struct ServiceTabs {
    route: Route,
    tabs: &'static [ServiceTab],
    selected: usize,
    /// Pestanas xa portadas, montadas a primeira vez que se abren.
    views: std::collections::HashMap<usize, AnyView>,
}

impl ServiceTabs {
    pub fn view(route: Route, tabs: &'static [ServiceTab], cx: &mut App) -> AnyView {
        // `const { tab = "general" } = Route.useSearch()`
        let selected = match &route {
            Route::Service { tab: Some(tab), .. } => tabs.iter().position(|t| t.value == tab).unwrap_or(0),
            _ => 0,
        };
        cx.new(|_| Self {
            route,
            tabs,
            selected,
            views: Default::default(),
        })
        .into()
    }
}

/// `tab(...)` das pestanas xa portadas (por `value`); o resto mostra de onde portalas.
fn ported(value: &str) -> Option<fn(&Route, &mut Window, &mut App) -> AnyView> {
    use crate::components::dashboard::{application, monitoring};
    match value {
        "domains" => Some(application::domains::tab),
        "schedules" => Some(application::schedules::tab),
        // compose usa `volumeBackups` como `value`.
        "volume-backups" | "volumeBackups" => Some(application::volume_backups::tab),
        "monitoring" => Some(monitoring::tab),
        "advanced" => Some(application::advanced::tab),
        "patches" => Some(application::patches::tab),
        _ => None,
    }
}

impl ServiceTabs {
    fn content(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let tab = &self.tabs[self.selected];
        let Some(build) = ported(tab.value) else {
            return div()
                .v_flex()
                .gap_2()
                .child(div().font_semibold().child(tab.title))
                .child(pending_from(tab.port_from, cx))
                .into_any_element();
        };
        let route = self.route.clone();
        self.views
            .entry(self.selected)
            .or_insert_with(|| build(&route, window, cx))
            .clone()
            .into_any_element()
    }

    fn body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let Route::Service { service_id, .. } = &self.route else {
            unreachable!("ServiceTabs só se usa en rutas de servizo")
        };
        let tab = &self.tabs[self.selected];
        // Dokploy garda a pestana en `?tab=<value>`.
        let url = format!("{}{}?tab={}", api::base_url(cx), self.route.path().split('?').next().unwrap_or_default(), tab.value);

        div()
            .v_flex()
            .size_full()
            .child(
                div()
                    .h_flex()
                    .gap_3()
                    .px_6()
                    .pt_5()
                    .pb_3()
                    .child(div().text_xl().font_semibold().child(self.route.title()))
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(service_id.clone()),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new("open-web")
                            .small()
                            .ghost()
                            .icon(IconName::ExternalLink)
                            .label("Abrir na web")
                            .on_click(move |_, _, cx| cx.open_url(&url)),
                    ),
            )
            .child(
                div().px_6().child(
                    TabBar::new("service-tabs")
                        .underline()
                        .selected_index(self.selected)
                        .children(self.tabs.iter().map(|t| Tab::from(t.title)))
                        .on_click(cx.listener(|this, ix: &usize, _, cx| {
                            this.selected = *ix;
                            cx.notify();
                        })),
                ),
            )
            .child(div().p_6().child(self.content(window, cx)))
    }
}

impl Render for ServiceTabs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Provisional: Dokploy usa `AdvanceBreadcrumb`.
        let list = vec![Entry::link("Projects", Route::Projects), Entry::page(self.route.title())];
        div()
            .flex()
            .flex_col()
            .w_full()
            .child(BreadcrumbSidebar::new(list))
            .child(self.body(window, cx))
    }
}
