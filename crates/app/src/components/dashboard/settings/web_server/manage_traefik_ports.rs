//! ≈ `settings/web-server/manage-traefik-ports.tsx`: diálogo "Additional Port Mappings"
//! (portos extra publicados polo contedor de Traefik).

use dokploy_api::routers::settings;
use dokploy_api::schema::settings::TraefikPort;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::settings::use_health_check_after_mutation::{self as health, Options};
use crate::components::dashboard::shared::form;
use crate::components::dashboard::shared::select_field::{self, State as SelectState};
use crate::components::dashboard::shared::show_external_credentials::api_message;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{self, Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::api;

const PROTOCOLS: [(&str, &str); 3] = [("tcp", "tcp"), ("udp", "udp"), ("sctp", "sctp")];

/// `<ManageTraefikPorts serverId>`
pub fn open(server_id: Option<String>, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| ManageTraefikPorts::new(server_id, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog.w(px(768.)).child(
            div()
                .id("traefik-ports-scroll")
                .max_h(window.viewport_size().height * 0.85)
                .overflow_y_scroll()
                .child(view.clone()),
        )
    });
}

struct Row {
    target: Entity<InputState>,
    published: Entity<InputState>,
    protocol: Entity<SelectState>,
    /// Erros de validación (`targetPort`, `publishedPort`).
    errors: (Option<&'static str>, Option<&'static str>),
}

pub struct ManageTraefikPorts {
    server_id: Option<String>,
    rows: Vec<Row>,
    pending: bool,
}

/// `Number(value)`; baleiro ou non numérico = 0 (falla `min(1)`).
fn port(state: &Entity<InputState>, cx: &App) -> u32 {
    form::value(state, cx).trim().parse().unwrap_or(0)
}

impl ManageTraefikPorts {
    fn new(server_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let server = server_id.clone();
        let request = api::call(cx, move |c| async move { settings::get_traefik_ports(&c, server.as_deref()).await });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(ports) = request.await {
                this.update_in(cx, |this, window, cx| {
                    this.rows = ports.iter().map(|p| Self::row(Some(p), window, cx)).collect();
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
        Self {
            server_id,
            rows: Vec::new(),
            pending: false,
        }
    }

    fn row(port: Option<&TraefikPort>, window: &mut Window, cx: &mut Context<Self>) -> Row {
        let value = |n: Option<u32>| n.filter(|n| *n != 0).map(|n| n.to_string()).unwrap_or_default();
        let input = |placeholder: &'static str, initial: String, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(initial))
        };
        Row {
            target: input("e.g. 8080", value(port.map(|p| p.target_port)), window, cx),
            published: input("e.g. 80", value(port.map(|p| p.published_port)), window, cx),
            protocol: select_field::state(port.map_or("tcp", |p| p.protocol.as_str()), PROTOCOLS, window, cx),
            errors: (None, None),
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut valid = true;
        let mut ports = Vec::new();
        for row in &mut self.rows {
            let (target, published) = (port(&row.target, cx), port(&row.published, cx));
            row.errors = (
                (target < 1).then_some("Target port is required"),
                (published < 1).then_some("Published port is required"),
            );
            valid &= row.errors == (None, None);
            ports.push(TraefikPort {
                target_port: target,
                published_port: published,
                protocol: select_field::value(&row.protocol, cx),
            });
        }
        cx.notify();
        if !valid {
            return;
        }
        self.pending = true;
        let server_id = self.server_id.clone();
        let request = api::call(cx, move |c| async move {
            settings::update_traefik_ports(&c, &ports, server_id.as_deref()).await
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = health::execute(cx, request, Options::new("Ports updated successfully")).await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                cx.notify();
                match result {
                    // `setOpen(false)`
                    Ok(()) => window.close_dialog(cx),
                    Err(err) => {
                        sonner::error(api_message(&err).unwrap_or_else(|| "Error updating Traefik ports".into()), cx);
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn render_row(&self, ix: usize, row: &Row, cx: &mut Context<Self>) -> Div {
        let field = |label: &'static str, control: AnyElement, error: Option<&'static str>| {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .flex_1()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color::muted_foreground())
                        .child(label),
                )
                .child(control)
                .when_some(error, |el, e| el.child(form::message(e)))
        };
        div()
            .flex()
            .items_end()
            .gap_4()
            .p_4()
            .rounded(radius::xl())
            .border_1()
            .border_color(color::alpha(color::foreground(), 0.1))
            .child(field("Target Port", form::input(&row.target).into_any_element(), row.errors.0))
            .child(field("Published Port", form::input(&row.published).into_any_element(), row.errors.1))
            .child(field(
                "Protocol",
                select_field::select(&row.protocol, "Select a protocol").into_any_element(),
                None,
            ))
            .child(
                Button::new(("remove-port", ix))
                    .variant(Variant::Ghost)
                    .size(Size::Icon)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.rows.remove(ix);
                        cx.notify();
                    }))
                    .child(icon::trash_2().text_color(color::muted_foreground())),
            )
    }
}

impl Render for ManageTraefikPorts {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.rows.len();
        let header = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child("Additional Port Mappings"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .text_base()
                            .text_color(color::muted_foreground())
                            .child("Add or remove additional ports for Traefik")
                            .child(div().text_sm().child(format!(
                                "{count} port mapping{} configured",
                                if count == 1 { "" } else { "s" }
                            ))),
                    )
                    .child(
                        Button::new("add-port-mapping")
                            .on_click(cx.listener(|this, _, window, cx| {
                                let row = Self::row(None, window, cx);
                                this.rows.push(row);
                                cx.notify();
                            }))
                            .child(icon(Lucide::Plus))
                            .child("Add Mapping"),
                    ),
            );

        let body = if self.rows.is_empty() {
            div()
                .flex()
                .w_full()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .pt_10()
                .child(icon(Lucide::ArrowRightLeft).size_8().text_color(color::muted_foreground()))
                .child(div().text_base().text_color(color::muted_foreground()).child("No port mappings configured"))
                .child(div().text_sm().text_color(color::muted_foreground()).child("Add one to get started"))
        } else {
            let rows: Vec<Div> = self.rows.iter().enumerate().map(|(ix, r)| self.render_row(ix, r, cx)).collect();
            div().flex().flex_col().gap_4().children(rows).child(alert_block(
                AlertType::Info,
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child("Each port mapping defines how external traffic reaches your containers through Traefik."),
                    )
                    .child(div().child(
                        "Target Port: The port inside your container that the service is listening on.",
                    ))
                    .child(div().child(
                        "Published Port: The port on your host machine that will be mapped to the target port.",
                    ))
                    .child(div().child(
                        "All ports are bound directly to the host machine, allowing Traefik to handle incoming traffic and route it appropriately to your services.",
                    )),
            ))
        };

        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(header)
            .child(
                div().flex().flex_col().gap_6().py_4().child(body).child(alert_block(
                    AlertType::Warning,
                    "The Traefik container will be recreated from scratch. This means the container will be deleted and created again, which may cause downtime in your applications.",
                )),
            )
            .child(
                div().flex().justify_end().child(
                    Button::new("save-traefik-ports")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child("Save"),
                ),
            )
    }
}
