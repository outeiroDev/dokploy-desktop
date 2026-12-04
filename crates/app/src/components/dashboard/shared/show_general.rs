//! ≈ `components/dashboard/<db>/general/show-general-<db>.tsx` (os seis son iguais salvo
//! textos): tarxeta "Deploy Settings" con Deploy (logs en vivo), Reload, Start/Stop e
//! Open Terminal. Tamén monta a pestana General enteira (`general_tab`).

use dokploy_api::schema::ServiceKind;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::database::{self, DatabaseSpec, DatabaseStore};
use super::drawer_logs::{self, DrawerLogs};
use super::show_external_credentials::ShowExternalCredentials;
use super::show_internal_credentials::ShowInternalCredentials;
use crate::components::shared::dialog_action;
use crate::components::shared::placeholder::pending_from;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::color;
use crate::utils::{api, session};

/// A pestana General: `ShowGeneral<Db>` + credenciais internas e externas (`flex flex-col gap-4 pt-2.5`).
pub fn general_tab(kind: ServiceKind, id: &str, window: &mut Window, cx: &mut App) -> AnyView {
    let general = cx.new(|cx| ShowGeneralDatabase::new(kind, id, cx));
    let internal = cx.new(|cx| ShowInternalCredentials::new(kind, id, cx));
    let external = cx.new(|cx| ShowExternalCredentials::new(kind, id, window, cx));
    cx.new(|_| GeneralTab {
        general,
        internal,
        external,
    })
    .into()
}

struct GeneralTab {
    general: Entity<ShowGeneralDatabase>,
    internal: Entity<ShowInternalCredentials>,
    external: Entity<ShowExternalCredentials>,
}

impl Render for GeneralTab {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .pt_2p5()
            .child(self.general.clone())
            .child(self.internal.clone())
            .child(self.external.clone())
    }
}

pub struct ShowGeneralDatabase {
    store: Entity<DatabaseStore>,
    spec: &'static DatabaseSpec,
    reloading: bool,
    starting: bool,
    stopping: bool,
    drawer: Entity<DrawerLogs>,
    /// `isDeploying`: a subscription `deployWithLogs` aberta.
    deploy: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl ShowGeneralDatabase {
    pub fn new(kind: ServiceKind, id: &str, cx: &mut Context<Self>) -> Self {
        let store = DatabaseStore::get(kind, id, cx);
        let subs = vec![
            cx.observe(&store, |_, _, cx| cx.notify()),
            cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
        ];
        Self {
            store,
            spec: database::spec(kind),
            reloading: false,
            starting: false,
            stopping: false,
            drawer: DrawerLogs::new(cx),
            deploy: None,
            _subs: subs,
        }
    }

    fn refetch(&self, cx: &mut App) {
        self.store.update(cx, |s, cx| s.reload(cx));
    }

    /// `setIsDeploying(true)`: abre o panel de logs e escoita `deployWithLogs`.
    fn deploy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (kind, id) = {
            let s = self.store.read(cx);
            (s.kind, s.id.clone())
        };
        self.drawer.update(cx, |d, cx| d.clear(cx));
        let drawer = self.drawer.clone();
        self.deploy = Some(drawer_logs::subscribe(
            cx,
            move |c, tx| async move { database::deploy_with_logs(&c, kind, &id, tx).await },
            move |this: &mut Self, line, cx| {
                drawer.update(cx, |d, cx| d.push(&line, cx));
                if line == "Deployment completed successfully!" {
                    this.deploy = None;
                }
                cx.notify();
            },
            |this, result, cx| {
                if let Err(err) = result {
                    eprintln!("Deployment logs error: {err:#}");
                }
                this.deploy = None;
                this.refetch(cx);
                cx.notify();
            },
        ));
        let this = cx.entity().downgrade();
        drawer_logs::open(
            self.drawer.clone(),
            move |_, cx| {
                // `onClose`: vacía os logs, corta a subscription e recarga.
                this.update(cx, |this, cx| {
                    this.drawer.update(cx, |d, cx| d.clear(cx));
                    this.deploy = None;
                    this.refetch(cx);
                    cx.notify();
                })
                .ok();
            },
            window,
            cx,
        );
        // `await new Promise((r) => setTimeout(r, 1000)); refetch();`
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(std::time::Duration::from_secs(1)).await;
            this.update(cx, |this, cx| this.refetch(cx)).ok();
        })
        .detach();
        cx.notify();
    }

    /// Reload / Start / Stop: a mutation, o toast e o `refetch()`.
    fn run(&mut self, action: Action, cx: &mut Context<Self>) {
        let (kind, id, app_name) = {
            let s = self.store.read(cx);
            (s.kind, s.id.clone(), s.data.as_ref().map(|d| d.app_name.clone()).unwrap_or_default())
        };
        let title = self.spec.title;
        let (ok, err) = match action {
            Action::Reload => (format!("{title} reloaded successfully"), format!("Error reloading {title}")),
            Action::Start => (format!("{title} started successfully"), format!("Error starting {title}")),
            Action::Stop => (format!("{title} stopped successfully"), format!("Error stopping {title}")),
        };
        self.set_pending(action, true);
        cx.notify();
        let request = api::call(cx, move |c| async move {
            match action {
                Action::Reload => database::reload(&c, kind, &id, &app_name).await,
                Action::Start => database::start(&c, kind, &id).await,
                Action::Stop => database::stop(&c, kind, &id).await,
            }
        });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.set_pending(action, false);
                match result {
                    Ok(()) => {
                        sonner::success(ok, None, cx);
                        this.refetch(cx);
                    }
                    Err(_) => {
                        sonner::error(err, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn set_pending(&mut self, action: Action, value: bool) {
        match action {
            Action::Reload => self.reloading = value,
            Action::Start => self.starting = value,
            Action::Stop => self.stopping = value,
        }
    }

    /// `<DialogAction title description onClick>` arredor do botón.
    fn confirm(
        &self,
        title: String,
        description: String,
        action: Option<Action>,
        cx: &mut Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let this = cx.entity().downgrade();
        move |_, window, cx| {
            let this = this.clone();
            dialog_action::confirm(window, cx, title.clone(), description.clone(), move |window, cx| {
                this.update(cx, |this, cx| match action {
                    Some(action) => this.run(action, cx),
                    None => this.deploy(window, cx),
                })
                .ok();
            });
        }
    }
}

#[derive(Clone, Copy)]
enum Action {
    Reload,
    Start,
    Stop,
}

/// Botón co tooltip de Radix (`TooltipContent sideOffset={5}`).
fn with_tooltip(id: &'static str, text: String, button: Button) -> Stateful<Div> {
    div()
        .id(id)
        .tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
        .child(button)
}

/// `<Icon className="size-4 mr-1" /> Label`
fn content(glyph: Lucide, label: &'static str) -> Div {
    div().flex().items_center().child(icon(glyph).mr_1()).child(label)
}

impl Render for ShowGeneralDatabase {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (kind, status) = {
            let store = self.store.read(cx);
            (store.kind, store.data.as_ref().and_then(|d| d.application_status.clone()))
        };
        // libsql non comproba permisos en Dokploy.
        let can_deploy = kind == ServiceKind::Libsql || session::session(cx).read(cx).permissions.can("deployment", "create");
        let spec = self.spec;
        let (title, name, reload_name, tip) = (spec.title, spec.confirm_name, spec.reload_name, spec.tooltip_name);

        let deploy = with_tooltip(
            "deploy-db",
            format!("Downloads and sets up the {tip} database"),
            Button::new("deploy-db-button")
                .variant(Variant::Default)
                .loading(status.as_deref() == Some("running"))
                .on_click(self.confirm(
                    format!("Deploy {title}"),
                    format!("Are you sure you want to deploy this {name}?"),
                    None,
                    cx,
                ))
                .child(content(Lucide::Rocket, "Deploy")),
        );
        let reload = with_tooltip(
            "reload-db",
            format!("Restart the {tip} service without rebuilding"),
            Button::new("reload-db-button")
                .variant(Variant::Secondary)
                .loading(self.reloading)
                .on_click(self.confirm(
                    format!("Reload {title}"),
                    format!("Are you sure you want to reload this {reload_name}?"),
                    Some(Action::Reload),
                    cx,
                ))
                .child(content(Lucide::RefreshCcw, "Reload")),
        );
        let start_stop = if status.as_deref() == Some("idle") {
            with_tooltip(
                "start-db",
                format!("Start the {tip} database (requires a previous successful setup)"),
                Button::new("start-db-button")
                    .variant(Variant::Secondary)
                    .loading(self.starting)
                    .on_click(self.confirm(
                        format!("Start {title}"),
                        format!("Are you sure you want to start this {name}?"),
                        Some(Action::Start),
                        cx,
                    ))
                    .child(content(Lucide::CircleCheck, "Start")),
            )
        } else {
            with_tooltip(
                "stop-db",
                format!("Stop the currently running {tip} database"),
                Button::new("stop-db-button")
                    .variant(Variant::Destructive)
                    .loading(self.stopping)
                    .on_click(self.confirm(
                        format!("Stop {title}"),
                        format!("Are you sure you want to stop this {name}?"),
                        Some(Action::Stop),
                        cx,
                    ))
                    .child(content(Lucide::Ban, "Stop")),
            )
        };
        let terminal = with_tooltip(
            "terminal-db",
            format!("Open a terminal to the {tip} container"),
            Button::new("terminal-db-button")
                .variant(Variant::Outline)
                .on_click(|_, window, cx| open_terminal_placeholder(window, cx))
                .child(content(Lucide::Terminal, "Open Terminal")),
        );

        card::card()
            .bg(color::background())
            .child(card::card_header().child(div().text_xl().font_weight(FontWeight::MEDIUM).child("Deploy Settings")))
            .child(
                card::card_content()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_4()
                    .when(can_deploy, |el| el.child(deploy).child(reload).child(start_stop))
                    .child(terminal),
            )
    }
}

/// `DockerTerminalModal` (`settings/web-server/docker-terminal-modal.tsx`) aínda non está
/// portado: o botón avisa de onde sacalo.
fn open_terminal_placeholder(window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, |dialog, _, cx| {
        dialog
            .w(px(512.))
            .title(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Docker Terminal"))
            .child(pending_from(&["dashboard/settings/web-server/docker-terminal-modal.tsx"], cx))
    });
}
