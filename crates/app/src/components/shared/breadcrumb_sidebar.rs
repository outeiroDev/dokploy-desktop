//! ≈ `components/shared/breadcrumb-sidebar.tsx`: cabeceira con `SidebarTrigger`,
//! separador, migas de pan (con desplegable opcional) e a hora do servidor.
//!
//! O layout úsaa fóra de proxectos; as páxinas de proxectos pintan a súa propia
//! (en Dokploy o layout non pinta cabeceira en `/dashboard/project*`).

use gpui_kit::component::button::{Button as KitButton, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::separator;
use crate::globals::color;
use crate::router::{self, Route};
use crate::utils::session;

/// `BreadcrumbEntry`
#[derive(Clone)]
pub struct Entry {
    pub name: SharedString,
    pub href: Option<Route>,
    pub dropdown_items: Vec<(SharedString, Route)>,
}

impl Entry {
    pub fn link(name: impl Into<SharedString>, href: Route) -> Self {
        Self {
            name: name.into(),
            href: Some(href),
            dropdown_items: Vec::new(),
        }
    }

    #[allow(dead_code)] // usábao `ServiceTabs`; as páxinas de servizo xa usan `AdvanceBreadcrumb`
    pub fn page(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            href: None,
            dropdown_items: Vec::new(),
        }
    }

    #[allow(dead_code)] // a páxina de ambiente xa usa `AdvanceBreadcrumb`
    pub fn dropdown(name: impl Into<SharedString>, items: Vec<(SharedString, Route)>) -> Self {
        Self {
            name: name.into(),
            href: None,
            dropdown_items: items,
        }
    }
}

#[derive(IntoElement)]
pub struct BreadcrumbSidebar {
    list: Vec<Entry>,
}

impl BreadcrumbSidebar {
    pub fn new(list: Vec<Entry>) -> Self {
        Self { list }
    }
}

impl RenderOnce for BreadcrumbSidebar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let collapsed = router::sidebar_collapsed(cx);
        let is_cloud = session::session(cx).read(cx).is_cloud;
        let last = self.list.len().saturating_sub(1);

        let mut crumbs: Vec<AnyElement> = Vec::new();
        for (i, entry) in self.list.into_iter().enumerate() {
            let item = if !entry.dropdown_items.is_empty() {
                let items = entry.dropdown_items.clone();
                KitButton::new(("crumb-dropdown", i))
                    .ghost()
                    .compact()
                    .label(entry.name.clone())
                    .icon(icon(Lucide::ChevronDown).size_4().text_color(color::alpha(color::muted_foreground(), 0.5)))
                    .text_color(color::muted_foreground())
                    .dropdown_menu(move |menu, _, _| {
                        items.iter().fold(menu, |menu, (name, route)| {
                            let route = route.clone();
                            menu.item(
                                PopupMenuItem::new(name.clone())
                                    .on_click(move |_, window, cx| router::navigate(route.clone(), window, cx)),
                            )
                        })
                    })
                    .into_any_element()
            } else if let Some(route) = entry.href {
                div()
                    .id(("crumb", i))
                    .cursor_pointer()
                    .hover(|s| s.text_color(color::foreground()))
                    .on_click(move |_, window, cx| router::navigate(route.clone(), window, cx))
                    .child(entry.name)
                    .into_any_element()
            } else {
                // `BreadcrumbPage`: `font-normal text-foreground`
                div().text_color(color::foreground()).child(entry.name).into_any_element()
            };
            crumbs.push(item);
            if i < last {
                crumbs.push(icon(Lucide::ChevronRight).size_3p5().into_any_element());
            }
        }

        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .when(collapsed, |el| el.h_12())
            .when(!collapsed, |el| el.h_16())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .px_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div().ml(px(-4.)).child(
                                    Button::new("sidebar-trigger")
                                        .variant(Variant::Ghost)
                                        .size(Size::IconXs)
                                        .on_click(|_, _, cx| router::toggle_sidebar(cx))
                                        .child(icon(Lucide::PanelLeft)),
                                ),
                            )
                            .child(separator::vertical().h_4().mr_2())
                            // `BreadcrumbList`: `gap-2.5 text-sm text-muted-foreground`
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2p5()
                                    .text_sm()
                                    .text_color(color::muted_foreground())
                                    .children(crumbs),
                            ),
                    )
                    .when(!is_cloud, |el| el.child(router::time_badge(cx))),
            )
    }
}
