//! ≈ `components/dashboard/shared/transfer-service.tsx`: move o servizo (volumes, mounts e
//! configuración) a outro servidor e desprégao alí, cos logs de `transfer.start` no panel.

use dokploy_api::routers::{server, transfer};
use dokploy_api::schema::ServiceKind;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::shared::drawer_logs::{self, DrawerLogs};
use super::form;
use super::select_field::{self, State as SelectFieldState};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::color;
use crate::utils::{api, session};

const LOCAL_SERVER: &str = "dokploy";

/// O botón da cabeceira (con `isLoading` mentres dura a transferencia).
pub struct TransferService {
    kind: ServiceKind,
    id: String,
    server_id: Option<String>,
    transferring: bool,
    drawer: Entity<DrawerLogs>,
    on_done: std::rc::Rc<dyn Fn(&mut App)>,
    _transfer: Option<Task<()>>,
}

impl TransferService {
    /// `on_done`: `utils.invalidate()` cando remata (ben ou mal).
    pub fn new(
        kind: ServiceKind,
        id: String,
        server_id: Option<String>,
        on_done: std::rc::Rc<dyn Fn(&mut App)>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            kind,
            id,
            server_id,
            transferring: false,
            drawer: DrawerLogs::new(cx),
            on_done,
            _transfer: None,
        }
    }

    pub fn set_server_id(&mut self, server_id: Option<String>) {
        self.server_id = server_id;
    }

    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        let server_id = self.server_id.clone();
        let form = cx.new(|cx| TransferForm::new(this, server_id, window, cx));
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .w(px(512.))
                .title(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Transfer to another server"))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::NORMAL)
                                .text_color(color::muted_foreground())
                                .child(
                                    "Moves this service with its volumes, bind mounts, file mounts and configuration to the selected server, then deploys it there.",
                                ),
                        ),
                )
                .child(form.clone())
        });
    }

    /// `onSubmit`: abre o panel e lanza `transfer.start`.
    fn start(&mut self, target: Option<String>, remove_source_data: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.drawer.update(cx, |d, cx| d.clear(cx));
        self.transferring = true;
        let (service_type, id) = (self.kind.router(), self.id.clone());
        let drawer = self.drawer.clone();
        self._transfer = Some(drawer_logs::subscribe(
            cx,
            move |c, tx| async move {
                transfer::start(&c, service_type, &id, target.as_deref(), remove_source_data, tx).await
            },
            move |this: &mut Self, line, cx| {
                drawer.update(cx, |d, cx| d.push(&line, cx));
                if line.starts_with("Transfer completed") {
                    this.transferring = false;
                    sonner::success("Service transferred successfully", None, cx);
                    this.finish(cx);
                } else if line.starts_with("Transfer failed") {
                    this.transferring = false;
                    sonner::error("Transfer failed, check the logs", cx);
                    this.finish(cx);
                }
                cx.notify();
            },
            |this, result, cx| {
                if let Err(err) = result {
                    sonner::error(format!("{err:#}"), cx);
                }
                this.transferring = false;
                cx.notify();
            },
        ));
        drawer_logs::open(self.drawer.clone(), |_, _| {}, window, cx);
        cx.notify();
    }

    fn finish(&self, cx: &mut Context<Self>) {
        (self.on_done)(cx);
    }
}

impl Render for TransferService {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Button::new("transfer-service")
            .variant(Variant::Ghost)
            .size(Size::Icon)
            .loading(self.transferring)
            .on_click(cx.listener(|this, _, window, cx| this.open(window, cx)))
            .when(!self.transferring, |b| {
                b.child(icon(Lucide::ArrowRightLeft).text_color(color::primary()))
            })
    }
}

struct TransferForm {
    owner: WeakEntity<TransferService>,
    /// `(serverId, name)` dos destinos posibles.
    targets: Option<Vec<(String, String)>>,
    select: Entity<SelectFieldState>,
    remove_source_data: bool,
    error: bool,
    _sub: Subscription,
}

impl TransferForm {
    fn new(
        owner: WeakEntity<TransferService>,
        server_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let select = select_field::state("", Vec::<(String, String)>::new(), window, cx);
        let sub = cx.subscribe(&select, |this, _, _: &select_field::Event, cx| {
            this.error = false;
            cx.notify();
        });
        // `targets`: el servidor de Dokploy (fóra de cloud e se o servizo está nun remoto) + o resto.
        let is_cloud = session::session(cx).read(cx).is_cloud;
        let request = api::call(cx, |c| async move { server::with_ssh_key_options(&c).await });
        cx.spawn_in(window, async move |this, cx| {
            let servers = request.await.unwrap_or_default();
            this.update_in(cx, |this, window, cx| {
                let mut targets = Vec::new();
                if !is_cloud && server_id.is_some() {
                    targets.push((LOCAL_SERVER.to_string(), "Dokploy Server".to_string()));
                }
                targets.extend(
                    servers
                        .into_iter()
                        .filter(|s| Some(&s.server_id) != server_id.as_ref())
                        .map(|s| (s.server_id, s.name)),
                );
                select_field::set_options(&this.select, targets.clone(), window, cx);
                this.targets = Some(targets);
                cx.notify();
            })
            .ok();
        })
        .detach();
        Self {
            owner,
            targets: None,
            select,
            remove_source_data: false,
            error: false,
            _sub: sub,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = select_field::value(&self.select, cx);
        if value.is_empty() {
            self.error = true;
            cx.notify();
            return;
        }
        let target = (value != LOCAL_SERVER).then_some(value);
        let remove = self.remove_source_data;
        window.close_dialog(cx);
        self.owner
            .update(cx, |owner, cx| owner.start(target, remove, window, cx))
            .ok();
    }
}

impl Render for TransferForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_targets = self.targets.as_ref().is_some_and(|t| !t.is_empty());
        let body = if self.targets.as_ref().is_some_and(Vec::is_empty) {
            alert_block(AlertType::Info, "There are no other servers available to transfer this service to.")
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(form::item(
                    form::label("Target server"),
                    select_field::select(&self.select, "Select a server"),
                    None,
                    self.error.then(|| "Select a target server".into()),
                ))
                .child(
                    Checkbox::new("remove-source-data")
                        .label("Remove volumes from the source server after the transfer")
                        .checked(self.remove_source_data)
                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                            this.remove_source_data = *checked;
                            cx.notify();
                        })),
                )
                .child(alert_block(
                    AlertType::Warning,
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .pl_4()
                        .children(
                            [
                                "The service is stopped while its data is copied.",
                                "Point your DNS records to the new server, certificates are issued again there.",
                                "Networks that only exist on the current server are detached.",
                                "Bind mount host paths are copied but never deleted from the source server.",
                            ]
                            .map(|line| div().child(format!("• {line}"))),
                        ),
                ))
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(body)
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("transfer-cancel")
                            .variant(Variant::Secondary)
                            .on_click(|_, window, cx| window.close_dialog(cx))
                            .child("Cancel"),
                    )
                    .when(has_targets, |el| {
                        el.child(
                            Button::new("transfer-submit")
                                .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                                .child("Transfer"),
                        )
                    }),
            )
    }
}
