//! ≈ `advanced/ports/handle-ports.tsx`: diálogo para crear ou editar un porto.

use dokploy_api::routers::port;
use dokploy_api::schema::port::PortInput;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::advanced::{ServiceData, reload};
use crate::components::dashboard::shared::form_select::{FormSelect, FormSelectEvent, SelectOption};
use crate::components::dashboard::shared::layout;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::{dialog, form, sonner};
use crate::utils::api::{self, error_message};

pub struct HandlePorts {
    service: Entity<ServiceData>,
    port_id: Option<String>,
    published_port: Entity<InputState>,
    publish_mode: Entity<FormSelect>,
    target_port: Entity<InputState>,
    protocol: Entity<FormSelect>,
    errors: [Option<SharedString>; 2],
    api_error: Option<SharedString>,
    pending: bool,
    _subscription: Subscription,
}

/// Abre o diálogo "Ports". Con `port_id` carga o porto e edítao.
pub fn open(service: Entity<ServiceData>, port_id: Option<String>, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| HandlePorts::new(service, port_id, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(512.))
            .title(dialog::header(
                "Ports",
                Some("Ports are used to expose your application to the internet.".into()),
            ))
            .child(view.clone())
    });
}

/// `1-65535` como en `z.number().int().min(1).max(65535)`.
fn parse_port(text: &str) -> Result<i64, SharedString> {
    let n = if text.trim().is_empty() { 0 } else { text.trim().parse::<i64>().map_err(|_| "Expected number")? };
    if n < 1 {
        Err("Number must be greater than or equal to 1".into())
    } else if n > 65535 {
        Err("Number must be less than or equal to 65535".into())
    } else {
        Ok(n)
    }
}

impl HandlePorts {
    fn new(service: Entity<ServiceData>, port_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let publish_mode = FormSelect::build(
            "Select a publish mode for the port",
            vec![SelectOption::new("ingress", "Ingress"), SelectOption::new("host", "Host")],
            cx,
        );
        publish_mode.update(cx, |s, cx| s.set_value("ingress", cx));
        let protocol = FormSelect::build(
            "Select a protocol",
            vec![SelectOption::new("tcp", "TCP"), SelectOption::new("udp", "UDP")],
            cx,
        );
        protocol.update(cx, |s, cx| s.set_value("tcp", cx));
        // `useWatch("publishMode")`: o aviso de Host.
        let subscription = cx.subscribe(&publish_mode, |_, _, _: &FormSelectEvent, cx| cx.notify());

        if let Some(id) = port_id.clone() {
            let request = api::call(cx, move |c| async move { port::one(&c, &id).await });
            cx.spawn_in(window, async move |this, cx| {
                if let Ok(p) = request.await {
                    this.update_in(cx, |this, window, cx| {
                        form::set_value(&this.published_port, p.published_port.to_string(), window, cx);
                        form::set_value(&this.target_port, p.target_port.to_string(), window, cx);
                        let mode = p.publish_mode.unwrap_or_else(|| "ingress".into());
                        this.publish_mode.update(cx, |s, cx| s.set_value(mode.clone(), cx));
                        this.protocol.update(cx, |s, cx| s.set_value(p.protocol.clone(), cx));
                        cx.notify();
                    })
                    .ok();
                }
            })
            .detach();
        }

        Self {
            service,
            port_id,
            published_port: form::input_state("1-65535", window, cx),
            publish_mode,
            target_port: form::input_state("1-65535", window, cx),
            protocol,
            errors: [None, None],
            api_error: None,
            pending: false,
            _subscription: subscription,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let published = parse_port(&form::value(&self.published_port, cx));
        let target = parse_port(&form::value(&self.target_port, cx));
        self.errors = [published.clone().err(), target.clone().err()];
        let (Ok(published_port), Ok(target_port)) = (published, target) else {
            cx.notify();
            return;
        };
        let editing = self.port_id.is_some();
        let input = PortInput {
            port_id: self.port_id.clone(),
            application_id: (!editing).then(|| self.service.read(cx).id.clone()),
            published_port,
            publish_mode: self.publish_mode.read(cx).selected().unwrap_or("ingress").to_string(),
            target_port,
            protocol: self.protocol.read(cx).selected().unwrap_or("tcp").to_string(),
        };
        self.pending = true;
        self.api_error = None;
        cx.notify();
        let request = api::call(cx, move |c| async move {
            if editing { port::update(&c, &input).await } else { port::create(&c, &input).await }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success(if editing { "Port Updated" } else { "Port Created" }, None, cx);
                        reload(&this.service, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        this.api_error = Some(error_message(&err).into());
                        sonner::error(
                            if editing { "Error updating the port" } else { "Error creating the port" },
                            cx,
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for HandlePorts {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let host = self.publish_mode.read(cx).selected() == Some("host");
        let label = |t: &'static str| form::label(t);
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.api_error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(form::field(label("Published Port"), form::input(&self.published_port), None, self.errors[0].clone()))
            .child(form::field(label("Published Port Mode"), self.publish_mode.clone(), None, None))
            .child(form::field(label("Target Port"), form::input(&self.target_port), None, self.errors[1].clone()))
            .child(form::field(label("Protocol"), self.protocol.clone(), None, None))
            .when(host, |el| {
                el.child(alert_block(
                    AlertType::Warning,
                    layout::rich(&[
                        ("Host Mode Limitation:", true),
                        (
                            " When using Host publish mode, Docker Swarm has limitations that prevent proper container updates during deployments. Old containers may not be replaced automatically. Consider using Ingress mode instead, or be prepared to manually stop/start the application after deployments.",
                            false,
                        ),
                    ]),
                ))
            })
            .child(
                div().flex().justify_end().child(
                    Button::new("submit-port")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child(if self.port_id.is_some() { "Update" } else { "Create" }),
                ),
            )
    }
}
