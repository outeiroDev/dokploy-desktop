//! ≈ `components/dashboard/shared/transfer-service.tsx`: mover un servizo a outro
//! servidor. A subscription `transfer.start` vai polo WebSocket de tRPC
//! (`/drawer-logs`) e os logs pintanse no `DrawerLogs` (un panel lateral).

use dokploy_api::routers::{server, transfer};
use dokploy_api::schema::ServiceKind;
use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::form;
use crate::components::dashboard::docker::logs::terminal_line::LogList;
use crate::components::dashboard::docker::logs::utils::{LogLine, parse_logs};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::select::Select;
use crate::components::ui::sonner;
use crate::globals::color;
use crate::utils::{Callback, api, session};

const LOCAL_SERVER: &str = "dokploy";

/// O disparador: `Button variant="ghost" size="icon"` co `ArrowRightLeft`.
pub fn trigger(loading: bool, on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Button {
    Button::new("transfer-service")
        .variant(Variant::Ghost)
        .size(Size::Icon)
        .loading(loading)
        .on_click(on_click)
        .when(!loading, |b| b.child(icon(Lucide::ArrowRightLeft).text_color(color::primary())))
}

/// Estado da transferencia (vive na páxina para que o botón mostre o spinner).
pub struct Transfer {
    pub transferring: bool,
    logs: Vec<LogLine>,
    list: LogList,
    _task: Option<Task<()>>,
}

impl Transfer {
    pub fn new() -> Self {
        Self {
            transferring: false,
            logs: Vec::new(),
            list: LogList::default(),
            _task: None,
        }
    }

    /// `onSubmit`: lanza a subscription e abre o panel de logs.
    #[allow(clippy::too_many_arguments)]
    fn start(
        &mut self,
        kind: ServiceKind,
        service_id: String,
        target: Option<String>,
        remove_source_data: bool,
        on_done: Callback,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.logs.clear();
        self.transferring = true;
        cx.notify();
        let (tx, mut rx) = mpsc::unbounded::<String>();
        let request = api::call(cx, move |c| async move {
            transfer::start_core(&c, kind.router(), &service_id, target.as_deref(), remove_source_data, tx).await
        });
        self._task = Some(cx.spawn_in(window, async move |this, cx| {
            while let Some(line) = rx.next().await {
                let alive = this.update_in(cx, |this, window, cx| {
                    this.logs.extend(parse_logs(&line));
                    if line.starts_with("Transfer completed") {
                        this.transferring = false;
                        sonner::success("Service transferred successfully", None, cx);
                        on_done(window, cx);
                    } else if line.starts_with("Transfer failed") {
                        this.transferring = false;
                        sonner::error("Transfer failed, check the logs", cx);
                        on_done(window, cx);
                    }
                    cx.notify();
                });
                if alive.is_err() {
                    return;
                }
            }
            let result = request.await;
            this.update(cx, |this, cx| {
                if let Err(err) = result {
                    sonner::error(format!("{err:#}"), cx);
                }
                this.transferring = false;
                cx.notify();
            })
            .ok();
        }));
        let entity = cx.entity();
        window.open_sheet(cx, move |sheet, _, _| {
            sheet
                .size(px(740.))
                .title(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child("Deployment Logs"))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::NORMAL)
                                .text_color(color::muted_foreground())
                                .child("Details of the request log entry."),
                        ),
                )
                .child(entity.clone())
        });
    }
}

impl Default for Transfer {
    fn default() -> Self {
        Self::new()
    }
}

impl Render for Transfer {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let empty = div()
            .flex()
            .size_full()
            .items_center()
            .justify_center()
            .text_color(color::muted_foreground())
            .child(icon(Lucide::LoaderCircle).size_6())
            .into_any_element();
        let logs = self.logs.clone();
        self.list.render("transfer-logs", &logs, true, "", px(720.), empty)
    }
}

/// O diálogo "Transfer to another server".
struct TransferDialog {
    kind: ServiceKind,
    service_id: String,
    transfer: Entity<Transfer>,
    targets: Option<Vec<(String, String)>>,
    target: Entity<Select>,
    target_error: bool,
    remove_source_data: bool,
    on_done: Callback,
}

/// Abre o diálogo. `server_id`: servidor actual do servizo (`None` = Dokploy).
pub fn open(
    kind: ServiceKind,
    service_id: String,
    server_id: Option<String>,
    transfer: Entity<Transfer>,
    on_done: Callback,
    window: &mut Window,
    cx: &mut App,
) {
    let is_cloud = session::session(cx).read(cx).is_cloud;
    let view = cx.new(|cx| {
        let target = cx.new(|_| Select::new("", 464.).placeholder("Select a server"));
        // `server.withSSHKey` sen o servidor actual (+ "Dokploy Server" se non é cloud).
        let request = api::call(cx, |c| async move { server::with_ssh_key(&c).await });
        let current = server_id.clone();
        cx.spawn(async move |this: WeakEntity<TransferDialog>, cx| {
            let servers = request.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                let mut targets = Vec::new();
                if !is_cloud && current.is_some() {
                    targets.push((LOCAL_SERVER.to_string(), "Dokploy Server".to_string()));
                }
                targets.extend(
                    servers
                        .into_iter()
                        .filter(|s| Some(&s.server_id) != current.as_ref())
                        .map(|s| (s.server_id, s.name)),
                );
                this.target.update(cx, |s, cx| s.set_options(targets.clone(), cx));
                this.targets = Some(targets);
                cx.notify();
            })
            .ok();
        })
        .detach();
        TransferDialog {
            kind,
            service_id,
            transfer,
            targets: None,
            target,
            target_error: false,
            remove_source_data: false,
            on_done,
        }
    });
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
            .child(view.clone())
    });
}

impl TransferDialog {
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = self.target.read(cx).value().to_string();
        if value.is_empty() {
            self.target_error = true;
            cx.notify();
            return;
        }
        let target = (value != LOCAL_SERVER).then_some(value);
        let (kind, id, remove, on_done) =
            (self.kind, self.service_id.clone(), self.remove_source_data, self.on_done.clone());
        window.close_dialog(cx);
        self.transfer
            .update(cx, |t, cx| t.start(kind, id, target, remove, on_done, window, cx));
    }
}

impl Render for TransferDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let transferring = self.transfer.read(cx).transferring;
        let has_targets = self.targets.as_ref().is_some_and(|t| !t.is_empty());
        let bullets = [
            "The service is stopped while its data is copied.",
            "Point your DNS records to the new server, certificates are issued again there.",
            "Networks that only exist on the current server are detached.",
            "Bind mount host paths are copied but never deleted from the source server.",
        ];
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when(self.targets.as_ref().is_some_and(Vec::is_empty), |el| {
                el.child(alert_block(
                    AlertType::Info,
                    "There are no other servers available to transfer this service to.",
                ))
            })
            .when(has_targets, |el| {
                el.child(
                    form::item()
                        .child(form::label("Target server"))
                        .child(self.target.clone())
                        .when(self.target_error, |el| el.child(form::message("Select a target server"))),
                )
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
                        .pl_1()
                        .children(bullets.iter().map(|b| div().child(format!("• {b}")))),
                ))
            })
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
                                .loading(transferring)
                                .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                                .child("Transfer"),
                        )
                    }),
            )
    }
}
