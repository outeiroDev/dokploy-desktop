//! ≈ `settings/web-server/update-webserver.tsx`: botón "Update Server" e o diálogo que
//! verifica PostgreSQL e Traefik, lanza `settings.updateServer` e espera a que o panel
//! volva responder.

use std::time::Duration;

use dokploy_api::routers::settings;
use dokploy_api::schema::settings::{InfrastructureHealth, ServiceStatus};
use gpui_kit::component::WindowExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::advanced::form::spinner;
use crate::components::dashboard::shared::show_external_credentials::api_message;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::api;

/// `<Button variant="secondary" className="relative w-full">` co punto verde (`animate-ping`).
pub fn button(id: impl Into<ElementId>, full_width: bool) -> Button {
    let button = Button::new(id)
        .variant(Variant::Secondary)
        .on_click(|_, window, cx| open(window, cx))
        .child(icon(Lucide::HardDriveDownload))
        .child(
            div()
                .absolute()
                .right(px(-4.))
                .top(px(-8.))
                .size_3()
                .child(div().absolute().size_full().rounded_full().bg(color::alpha(rgb(0x05df72).into(), 0.75)))
                .child(div().relative().size_3().rounded_full().bg(color::green_500())),
        )
        .child("Update Server");
    if full_width { button.full_width() } else { button }
}

pub fn open(window: &mut Window, cx: &mut App) {
    let view = cx.new(|_| UpdateWebServer {
        state: ModalState::Idle,
        health: None,
    });
    window.open_dialog(cx, move |dialog, _, cx| {
        // Durante a actualización non se pode pechar (`handleClose`).
        let updating = view.read(cx).state == ModalState::Updating;
        dialog
            .w(px(512.))
            .close_button(false)
            .overlay_closable(!updating)
            .keyboard(!updating)
            .child(view.clone())
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModalState {
    Idle,
    Checking,
    Results,
    Updating,
}

pub struct UpdateWebServer {
    state: ModalState,
    health: Option<InfrastructureHealth>,
}

impl UpdateWebServer {
    fn all_healthy(&self) -> bool {
        self.health.as_ref().is_some_and(|h| h.postgres.healthy() && h.traefik.healthy())
    }

    /// `handleVerify`
    fn verify(&mut self, cx: &mut Context<Self>) {
        self.state = ModalState::Checking;
        self.health = None;
        cx.notify();
        let request = api::call(cx, |c| async move { settings::check_infrastructure_health(&c).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.health = result.ok();
                this.state = ModalState::Results;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `handleConfirm`: actualiza, espera 8 s e consulta a saúde ata que responda.
    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state = ModalState::Updating;
        cx.notify();
        let request = api::call(cx, |c| async move { settings::update_server(&c).await });
        cx.spawn_in(window, async move |this, cx| {
            if let Err(err) = request.await {
                this.update(cx, |this, cx| {
                    this.state = ModalState::Results;
                    sonner::error(
                        api_message(&err).unwrap_or_else(|| {
                            "An error occurred while updating the server, please try again.".into()
                        }),
                        cx,
                    );
                    cx.notify();
                })
                .ok();
                return;
            }
            cx.background_executor().timer(Duration::from_secs(8)).await;
            loop {
                let check = cx.update(|_, cx| api::call(cx, |c| async move { settings::health(&c).await }));
                if let Ok(check) = check
                    && check.await.is_ok()
                {
                    break;
                }
                cx.background_executor().timer(Duration::from_secs(2)).await;
            }
            // Dokploy recarga a páxina: aquí pechamos os diálogos.
            cx.update(|window, cx| {
                sonner::success(
                    "The server has been updated. The page will be reloaded to reflect the changes...",
                    None,
                    cx,
                );
                window.close_all_dialogs(cx);
            })
            .ok();
        })
        .detach();
    }
}

/// `<ServiceStatusItem name service />`
fn service_status_item(name: &'static str, service: &ServiceStatus) -> Div {
    let healthy = service.healthy();
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(if healthy {
            icon(Lucide::CircleCheck).text_color(color::green_500())
        } else {
            icon(Lucide::CircleX).text_color(color::red_500())
        })
        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(name))
        .when_some(service.message.clone().filter(|_| !healthy), |el, m| {
            el.child(div().text_xs().text_color(color::muted_foreground()).child(format!("— {m}")))
        })
}

/// Aviso amarelo (`border-yellow-500/30 bg-yellow-500/10`).
fn warning(text: &'static str) -> Div {
    div()
        .flex()
        .items_start()
        .gap_2()
        .p_3()
        .rounded(radius::md())
        .border_1()
        .border_color(color::alpha(color::yellow_500(), 0.3))
        .bg(color::alpha(color::yellow_500(), 0.1))
        .child(icon(Lucide::TriangleAlert).text_color(color::yellow_500()).mt_0p5().flex_shrink_0())
        // `dark:text-yellow-400`
        .child(div().text_sm().text_color(rgb(0xfdc700)).child(text))
}

impl Render for UpdateWebServer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let all_healthy = self.all_healthy();
        let title = match self.state {
            ModalState::Idle => "Are you absolutely sure?",
            ModalState::Checking => "Verifying Services...",
            ModalState::Results if all_healthy => "Ready to Update",
            ModalState::Results => "Service Issues Detected",
            ModalState::Updating => "Server update in progress",
        };
        let muted = |el: Div| el.text_sm().text_color(color::muted_foreground());

        let body: AnyElement = match (self.state, &self.health) {
            (ModalState::Idle, _) => muted(div().flex().flex_col().gap_4())
                .child("This will update the web server to the new version. You will not be able to use the panel during the update process. The page will be reloaded once the update is finished.")
                .child("We recommend verifying that all services are running before updating.")
                .into_any_element(),
            (ModalState::Checking, _) => muted(div().flex().items_center().gap_2())
                .child(spinner(px(16.)))
                .child("Checking PostgreSQL and Traefik...")
                .into_any_element(),
            (ModalState::Results, Some(health)) => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(service_status_item("PostgreSQL", &health.postgres))
                        .child(service_status_item("Traefik", &health.traefik)),
                )
                .child(if all_healthy {
                    muted(div()).child("All services are running. You can proceed with the update.")
                } else {
                    warning("Some services are not healthy. You can still proceed with the update.")
                })
                .into_any_element(),
            (ModalState::Results, None) => {
                warning("Could not verify services. You can still proceed with the update.").into_any_element()
            }
            (ModalState::Updating, _) => muted(div().flex().items_center().gap_2())
                .child(spinner(px(16.)))
                .child("The server is being updated, please wait...")
                .into_any_element(),
        };

        let footer = matches!(self.state, ModalState::Idle | ModalState::Results).then(|| {
            let results = self.state == ModalState::Results;
            div()
                .flex()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("update-webserver-cancel")
                        .variant(Variant::Outline)
                        .on_click(|_, window, cx| window.close_dialog(cx))
                        .child("Cancel"),
                )
                .child(
                    Button::new("update-webserver-verify")
                        .variant(Variant::Secondary)
                        .on_click(cx.listener(|this, _, _, cx| this.verify(cx)))
                        .child(icon(Lucide::RefreshCw))
                        .child(if results { "Re-check" } else { "Verify Status" }),
                )
                .child(
                    Button::new("update-webserver-confirm")
                        .on_click(cx.listener(|this, _, window, cx| this.confirm(window, cx)))
                        .child(if results && !all_healthy { "Confirm Anyway" } else { "Confirm" }),
                )
        });

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::MEDIUM).child(title))
                    .child(body),
            )
            .children(footer)
    }
}
