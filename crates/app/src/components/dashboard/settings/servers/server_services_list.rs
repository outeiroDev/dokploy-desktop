//! ≈ `components/dashboard/settings/servers/server-services-list.tsx`: os servizos dun
//! servidor (`server.getServices`) con ligazón e borrado (`useServerServices`).

use dokploy_api::routers;
use dokploy_api::schema::ServiceKind;
use dokploy_api::schema::server::ServerService;
use gpui_kit::component::WindowExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::ui::{self, fetch};
use crate::components::shared::dialog_action;
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{self, Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::router::{self, Route};

/// `serviceTypeLabel`
fn type_label(kind: &str) -> &'static str {
    match kind {
        "application" => "Application",
        "compose" => "Compose",
        "postgres" => "Postgres",
        "mysql" => "MySQL",
        "mariadb" => "MariaDB",
        "mongo" => "MongoDB",
        "redis" => "Redis",
        "libsql" => "LibSQL",
        _ => "",
    }
}

fn service_kind(kind: &str) -> Option<ServiceKind> {
    ServiceKind::ALL.into_iter().find(|k| k.router() == kind)
}

pub enum ServicesEvent {
    /// Borrouse un servizo (`utils.server.all.invalidate()`).
    Deleted,
}

/// `useServerServices(serverId, open)` + `ServerServicesList`.
pub struct ServerServices {
    server_id: String,
    pub services: Option<Vec<ServerService>>,
    deleting_id: Option<String>,
}

impl EventEmitter<ServicesEvent> for ServerServices {}

impl ServerServices {
    pub fn new(server_id: String, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            server_id,
            services: None,
            deleting_id: None,
        };
        this.refetch(cx);
        this
    }

    fn refetch(&mut self, cx: &mut Context<Self>) {
        let id = self.server_id.clone();
        fetch(cx, move |c| async move { routers::server::get_services(&c, &id).await }, |this: &mut Self, r, _| {
            this.services = Some(r.unwrap_or_default());
        });
    }

    /// `deleteService`: `application.delete`, `compose.delete` (sen volumes) ou `<bd>.remove`.
    fn delete(&mut self, service: ServerService, cx: &mut Context<Self>) {
        let Some(kind) = service_kind(&service.kind) else { return };
        self.deleting_id = Some(service.id.clone());
        let (id, name) = (service.id.clone(), service.name.clone());
        fetch(cx, move |c| async move { routers::remove(&c, kind, &id, false).await.map(drop) }, move |this: &mut Self, r, cx| {
            this.deleting_id = None;
            match r {
                Ok(()) => {
                    sonner::success(format!("{name} deleted successfully"), None, cx);
                    this.refetch(cx);
                    cx.emit(ServicesEvent::Deleted);
                }
                Err(err) => {
                    sonner::error(ui::message(&err), cx);
                }
            }
        });
        cx.notify();
    }
}

impl Render for ServerServices {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let services = self.services.clone().unwrap_or_default();
        let this = cx.entity().downgrade();
        div()
            .id("server-services-list")
            .flex()
            .flex_col()
            .gap_2()
            .max_h(px(288.))
            .overflow_y_scroll()
            .pr_1()
            .children(services.into_iter().enumerate().map(|(i, service)| {
                let deleting = self.deleting_id.as_deref() == Some(service.id.as_str());
                let url = service.url.clone();
                let to_delete = service.clone();
                let this = this.clone();
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .p_2()
                    .rounded(radius::lg())
                    .border_1()
                    .border_color(color::border())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .min_w_0()
                            .child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).child(service.name.clone()))
                            .child(badge(BadgeVariant::Outline, type_label(&service.kind))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap_1()
                            .child(
                                // `<a href={service.url} target="_blank">`: aquí abre a páxina do servizo.
                                Button::new(("service-open", i))
                                    .variant(Variant::Ghost)
                                    .size(Size::IconXs)
                                    .on_click(move |_, window, cx| {
                                        if let Some(route) = Route::parse(&url) {
                                            window.close_all_dialogs(cx);
                                            router::navigate(route, window, cx);
                                        }
                                    })
                                    .child(icon(Lucide::ExternalLink)),
                            )
                            .child(
                                Button::new(("service-delete", i))
                                    .variant(Variant::Ghost)
                                    .size(Size::IconXs)
                                    .disabled(deleting)
                                    .text_color(color::destructive())
                                    .on_click(move |_, window, cx| {
                                        let (this, service) = (this.clone(), to_delete.clone());
                                        dialog_action::confirm(
                                            window,
                                            cx,
                                            "Delete Service",
                                            format!(
                                                "This will permanently delete \"{}\" and all its associated data.",
                                                service.name
                                            ),
                                            move |_, cx| {
                                                let service = service.clone();
                                                this.update(cx, |this, cx| this.delete(service, cx)).ok();
                                            },
                                        );
                                    })
                                    .when(deleting, |b| b.child(ui::spinner(("service-deleting", i))))
                                    .when(!deleting, |b| b.child(icon::trash_2())),
                            ),
                    )
            }))
    }
}
