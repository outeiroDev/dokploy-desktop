//! ≈ `advanced/ports/show-port.tsx`: portos publicados da aplicación.

use dokploy_api::routers::port;
use dokploy_api::schema::port::Port;
use gpui_kit::*;

use super::handle_ports;
use crate::components::dashboard::application::advanced::{ServiceData, reload};
use crate::components::dashboard::shared::layout;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::dialog_action;
use crate::components::ui::button::Button;
use crate::components::ui::card;
use crate::components::ui::icon::Lucide;
use crate::utils::api::{self, OnError};

pub struct ShowPorts {
    service: Entity<ServiceData>,
    removing: bool,
    _observe: Subscription,
}

impl ShowPorts {
    pub fn new(service: Entity<ServiceData>, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe(&service, |_, _, cx| cx.notify());
        Self {
            service,
            removing: false,
            _observe: observe,
        }
    }

    fn add_button(&self, id: &'static str) -> Button {
        let service = self.service.clone();
        Button::new(id)
            .on_click(move |_, window, cx| handle_ports::open(service.clone(), None, window, cx))
            .child("Add Port")
    }

    fn delete(&mut self, port_id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.removing = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { port::delete(&c, &port_id).await });
        api::mutate(
            request,
            "Port deleted successfully",
            OnError::Toast("Error deleting port"),
            window,
            cx,
            |this, _, _, cx| {
                this.removing = false;
                reload(&this.service, cx);
            },
        );
    }

    fn row(&self, ix: usize, p: &Port, cx: &Context<Self>) -> Div {
        let (service, id) = (self.service.clone(), p.port_id.clone());
        let this = cx.entity().downgrade();
        let delete_id = p.port_id.clone();
        layout::list_row(
            [
                layout::detail("Published Port", p.published_port.to_string()),
                layout::detail(
                    "Published Port Mode",
                    p.publish_mode.clone().unwrap_or_default().to_uppercase(),
                ),
                layout::detail("Target Port", p.target_port.to_string()),
                layout::detail("Protocol", p.protocol.to_uppercase()),
            ],
            div()
                .flex()
                .gap_4()
                .child(
                    layout::edit_button(("port-edit", ix))
                        .on_click(move |_, window, cx| handle_ports::open(service.clone(), Some(id.clone()), window, cx)),
                )
                .child(layout::delete_button(("port-delete", ix)).loading(self.removing).on_click(
                    move |_, window, cx| {
                        let (this, id) = (this.clone(), delete_id.clone());
                        dialog_action::confirm(
                            window,
                            cx,
                            "Delete Port",
                            "Are you sure you want to delete this port?",
                            move |window, cx| {
                                this.update(cx, |this, cx| this.delete(id.clone(), window, cx)).ok();
                            },
                        );
                    },
                )),
        )
    }
}

impl Render for ShowPorts {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ports: Option<Vec<Port>> = self
            .service
            .read(cx)
            .list_value("ports")
            .map(|v| serde_json::from_value(v).unwrap_or_default());
        let has_ports = ports.as_ref().is_some_and(|p| !p.is_empty());

        let body = match &ports {
            Some(list) if list.is_empty() => layout::empty_state(
                Lucide::Rss,
                "No ports configured",
                Some(self.add_button("add-port-empty").into_any_element()),
            ),
            _ => div()
                .flex()
                .flex_col()
                .pt_2()
                .gap_4()
                .child(alert_block(
                    AlertType::Info,
                    "Please remember to click Redeploy after adding, editing, or deleting the ports to apply the changes.",
                ))
                .child(
                    div().flex().flex_col().gap_6().children(
                        ports
                            .iter()
                            .flatten()
                            .enumerate()
                            .map(|(ix, p)| self.row(ix, p, cx)),
                    ),
                ),
        };

        let mut header = card::card_header()
            .flex_row()
            .flex_wrap()
            .justify_between()
            .gap_4()
            .child(layout::header_text(
                "Ports",
                "the ports allows you to expose your application to the internet",
            ));
        if has_ports {
            header = header.child(self.add_button("add-port"));
        }
        layout::card()
            .child(header)
            .child(card::card_content().flex().flex_col().gap_4().child(body))
    }
}
