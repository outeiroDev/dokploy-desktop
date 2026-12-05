//! ≈ `components/dashboard/settings/web-server/docker-terminal-modal.tsx`: "Docker Terminal"
//! dun servizo: selector cos contedores que casan co `appName` e o terminal do escollido.
//! Úsano os botóns "Open Terminal" das páxinas de application, compose e bases de datos.

use dokploy_api::routers::docker;
use dokploy_api::schema::docker::AppContainer;
use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use crate::components::dashboard::docker::terminal::docker_terminal::DockerTerminal;
use crate::components::dashboard::docker::terminal::docker_terminal_modal::{MODAL_WIDTH, terminal_dialog, title};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::select::{Select, SelectEvent};
use crate::globals::{color, radius};
use crate::utils::api;

/// Ancho do `SelectTrigger` (todo o diálogo menos o padding).
const SELECT_WIDTH: f32 = MODAL_WIDTH - 32.;

/// Abre o modal. `app_type` é o `composeType` (`docker-compose` ou `stack`) nos compose
/// e `None` no resto; `service_id` é o id do servizo (o servidor comproba que o contedor é del).
pub fn open(
    app_name: String,
    server_id: Option<String>,
    app_type: Option<String>,
    service_id: Option<String>,
    window: &mut Window,
    cx: &mut App,
) {
    let modal = cx.new(|cx| DockerTerminalModal::new(app_name, server_id, app_type, service_id, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        terminal_dialog(dialog)
            .title(title("Docker Terminal", "Easy way to access to docker container"))
            .child(modal.clone())
    });
}

/// Etiqueta da opción: `{name} ({containerId}) <Badge>{state}</Badge>` (o `Select` só pinta texto).
fn label(container: &AppContainer) -> String {
    format!("{} ({}) {}", container.name, container.container_id, container.state)
}

struct DockerTerminalModal {
    containers: Option<Vec<AppContainer>>,
    select: Entity<Select>,
    terminal: Entity<DockerTerminal>,
    _sub: Subscription,
}

impl DockerTerminalModal {
    fn new(
        app_name: String,
        server_id: Option<String>,
        app_type: Option<String>,
        service_id: Option<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        let server_id = server_id.filter(|s| !s.is_empty());
        let select = cx.new(|_| Select::new("", SELECT_WIDTH).placeholder("Select a container"));
        let terminal = cx.new(|cx| DockerTerminal::new(None, server_id.clone(), service_id, cx));
        let sub = cx.subscribe(&select, |this, select, _: &SelectEvent, cx| {
            let id = select.read(cx).value().to_string();
            this.terminal.update(cx, |t, cx| t.set_container(Some(id), cx));
        });
        let mut this = Self {
            containers: None,
            select,
            terminal,
            _sub: sub,
        };
        this.load(app_name, server_id, app_type, cx);
        this
    }

    /// `api.docker.getContainersByAppNameMatch` (`enabled: !!appName`) e, ao chegar,
    /// selecciona o primeiro contedor.
    fn load(&mut self, app_name: String, server_id: Option<String>, app_type: Option<String>, cx: &mut Context<Self>) {
        if app_name.is_empty() {
            return;
        }
        let request = api::call(cx, move |c| async move {
            docker::get_containers_by_app_name_match(&c, &app_name, app_type.as_deref(), server_id.as_deref()).await
        });
        cx.spawn(async move |this, cx| {
            let list = request.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                let first = list.first().map(|c| c.container_id.clone());
                let options: Vec<(String, String)> = list.iter().map(|c| (c.container_id.clone(), label(c))).collect();
                this.select.update(cx, |s, cx| {
                    *s = Select::new(first.clone().unwrap_or_default(), SELECT_WIDTH)
                        .placeholder("Select a container")
                        .options(options);
                    cx.notify();
                });
                if first.is_some() {
                    this.terminal.update(cx, |t, cx| t.set_container(first, cx));
                }
                this.containers = Some(list);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for DockerTerminalModal {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let select = match &self.containers {
            // `isPending`: "Loading..." co spinner dentro do trigger.
            None => div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .h_10()
                .px_3()
                .rounded(radius::lg())
                .border_1()
                .border_color(color::input())
                .bg(color::alpha(color::input(), 0.3))
                .text_sm()
                .text_color(color::muted_foreground())
                .child("Loading...")
                .child(icon(Lucide::LoaderCircle).size_4())
                .into_any_element(),
            Some(list) => div()
                .flex()
                .flex_col()
                .gap_1()
                .child(self.select.clone())
                .child(
                    div()
                        .text_xs()
                        .text_color(color::muted_foreground())
                        .child(format!("Containers ({})", list.len())),
                )
                .into_any_element(),
        };
        div().flex().flex_col().gap_4().child(select).child(self.terminal.clone())
    }
}
