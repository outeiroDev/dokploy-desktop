//! ≈ `components/dashboard/settings/servers/delete-server-modal.tsx`: borrar un servidor.
//! Só se pode se non lle quedan servizos; se os hai, lístanse para borralos antes.

use dokploy_api::routers::server;
use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use super::OnChange;
use super::server_services_list::{ServerServices, ServicesEvent};
use super::ui;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::color;

pub fn open(server_id: String, server_name: String, on_deleted: OnChange, window: &mut Window, cx: &mut App) {
    let description = format!("This will permanently delete \"{server_name}\" and all associated data.");
    let view = cx.new(|cx| DeleteServerModal::new(server_id, server_name, on_deleted, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(512.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Delete Server"))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child(description.clone()),
                    ),
            )
            .child(view.clone())
    });
}

pub struct DeleteServerModal {
    server_id: String,
    server_name: String,
    services: Entity<ServerServices>,
    deleting: bool,
    on_deleted: OnChange,
    _subs: Vec<Subscription>,
}

impl DeleteServerModal {
    fn new(server_id: String, server_name: String, on_deleted: OnChange, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let services = cx.new(|cx| ServerServices::new(server_id.clone(), cx));
        let subs = vec![
            cx.observe(&services, |_, _, cx| cx.notify()),
            // `utils.server.all.invalidate()`
            cx.subscribe_in(&services, window, |this, _, _: &ServicesEvent, window, cx| (this.on_deleted)(window, cx)),
        ];
        Self {
            server_id,
            server_name,
            services,
            deleting: false,
            on_deleted,
            _subs: subs,
        }
    }

    fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.deleting = true;
        let (id, name) = (self.server_id.clone(), self.server_name.clone());
        let request = crate::utils::api::call(cx, move |c| async move { server::remove(&c, &id).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.deleting = false;
                match result {
                    Ok(removed) => {
                        sonner::success(format!("Server {name} deleted successfully"), None, cx);
                        if let Some(warning) = removed.vector_agent_removal_warning {
                            sonner::error(
                                format!(
                                    "Couldn't reach this host to remove the Vector logs and metrics agent; if it was deployed it may still be running: {warning}"
                                ),
                                cx,
                            );
                        }
                        window.close_dialog(cx);
                        (this.on_deleted)(window, cx);
                    }
                    Err(err) => {
                        sonner::error(ui::message(&err), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
}

impl Render for DeleteServerModal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let services = self.services.read(cx).services.clone();
        let count = services.as_ref().map_or(0, Vec::len);
        let can_delete = services.is_some() && count == 0;
        let body = match services {
            None => div()
                .flex()
                .justify_center()
                .py_6()
                .child(ui::spin("delete-server-loading", icon(Lucide::LoaderCircle).size_5().text_color(color::muted_foreground()))),
            Some(_) if can_delete => div().child(alert_block(
                AlertType::Info,
                "No services are associated with this server. You can delete it safely.",
            )),
            Some(_) => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(alert_block(
                    AlertType::Warning,
                    format!(
                        "This server has {count} service{} associated. Delete them before removing the server.",
                        if count == 1 { "" } else { "s" }
                    ),
                ))
                .child(self.services.clone()),
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(body)
            // `DialogFooter`
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("cancel-delete-server")
                            .variant(Variant::Outline)
                            .on_click(|_, window, cx| window.close_dialog(cx))
                            .child("Cancel"),
                    )
                    .child(
                        Button::new("confirm-delete-server")
                            .variant(Variant::Destructive)
                            .disabled(!can_delete || self.deleting)
                            .on_click(cx.listener(|this, _, window, cx| this.delete(window, cx)))
                            .child("Delete Server"),
                    ),
            )
    }
}
