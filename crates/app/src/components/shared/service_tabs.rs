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

/// Contido das pestanas xa portadas: `Some(vista)` para o `value` dado (`None` = pendente).
pub type TabContent = fn(&Route, &str, &mut Window, &mut App) -> Option<AnyView>;

pub struct ServiceTabs {
    route: Route,
    tabs: &'static [ServiceTab],
    selected: usize,
    content: Option<TabContent>,
    /// Vistas xa montadas por índice de pestana (conservan o estado ao cambiar).
    views: std::collections::HashMap<usize, AnyView>,
}

impl ServiceTabs {
    pub fn view(route: Route, tabs: &'static [ServiceTab], cx: &mut App) -> AnyView {
        Self::view_with(route, tabs, None, cx)
    }

    /// Como `view`, montando as pestanas portadas con `content`.
    pub fn view_with(route: Route, tabs: &'static [ServiceTab], content: Option<TabContent>, cx: &mut App) -> AnyView {
        // `const { tab = "general" } = Route.useSearch()`
        let selected = match &route {
            Route::Service { tab: Some(tab), .. } => tabs.iter().position(|t| t.value == tab).unwrap_or(0),
            _ => 0,
        };
        cx.new(|_| Self {
            route,
            tabs,
            selected,
            content,
            views: Default::default(),
        })
        .into()
    }
}

impl ServiceTabs {
    fn body(&mut self, content: Option<AnyView>, cx: &mut Context<Self>) -> Div {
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
            .child(match content {
                Some(view) => div().px_6().pb_6().child(view),
                None => div()
                    .v_flex()
                    .gap_2()
                    .p_6()
                    .child(div().font_semibold().child(tab.title))
                    .child(pending_from(tab.port_from, cx)),
            })
    }
}

impl Render for ServiceTabs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match (self.content, self.views.get(&self.selected)) {
            (_, Some(view)) => Some(view.clone()),
            (Some(build), None) => {
                let view = build(&self.route, self.tabs[self.selected].value, window, cx);
                if let Some(view) = &view {
                    self.views.insert(self.selected, view.clone());
                }
                view
            }
            (None, None) => None,
        };
        // Provisional: Dokploy usa `AdvanceBreadcrumb`.
        let list = vec![Entry::link("Projects", Route::Projects), Entry::page(self.route.title())];
        div()
            .flex()
            .flex_col()
            .w_full()
            .child(BreadcrumbSidebar::new(list))
            .child(self.body(content, cx))
    }
}
