//! ≈ `free/container/show-free-compose-monitoring.tsx` (`ComposeFreeMonitoring`): escoller
//! un contedor do compose (`docker.getContainersByAppNameMatch`), reinicialo e ver a súa
//! monitorización. `paid/container/show-paid-compose-monitoring.tsx` é igual coa de pago,
//! así que as dúas usan `ComposeMonitoring` co seu propio contido.

use std::rc::Rc;

use dokploy_api::routers::docker;
use dokploy_api::schema::docker::AppContainer;
use gpui_kit::component::searchable_list::{SearchableGroup, SearchableListItem, SearchableVec};
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::show_free_container_monitoring::ContainerFreeMonitoring;
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::Button;
use crate::components::ui::card::{card_content, card_header, card_title, description};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::color;
use crate::utils::api;

/// `badgeStateColor` de `application/logs/show.tsx`.
pub fn badge_state_color(state: &str) -> BadgeVariant {
    match state {
        "running" | "ready" => BadgeVariant::Green,
        "exited" | "shutdown" => BadgeVariant::Red,
        "accepted" | "created" => BadgeVariant::Blue,
        _ => BadgeVariant::Default,
    }
}

/// `<SelectItem value={container.name}>{name} ({containerId}) <Badge>{state}</Badge></SelectItem>`
#[derive(Clone)]
pub struct ContainerItem(pub AppContainer);

impl SearchableListItem for ContainerItem {
    type Value = String;

    fn title(&self) -> SharedString {
        format!("{} ({})", self.0.name, self.0.container_id).into()
    }

    fn render(&self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(self.title())
            .child(badge(badge_state_color(&self.0.state), self.0.state.clone()))
    }

    fn value(&self) -> &String {
        &self.0.name
    }
}

type Containers = SearchableVec<SearchableGroup<ContainerItem>>;

/// Constrúe o contido para o contedor escollido (`appName` do contedor).
pub type Content = Rc<dyn Fn(String, &mut Window, &mut App) -> AnyView>;

pub struct ComposeMonitoring {
    server_id: Option<String>,
    containers: Vec<AppContainer>,
    loading: bool,
    select: Entity<SelectState<Containers>>,
    /// `containerAppName` / `containerId`
    selected: Option<AppContainer>,
    restarting: bool,
    build: Content,
    content: Option<AnyView>,
    _subscription: Subscription,
}

impl ComposeMonitoring {
    /// `app_type`: `"stack" | "docker-compose"`.
    pub fn new(
        app_name: String,
        app_type: &'static str,
        server_id: Option<String>,
        build: Content,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let select = cx.new(|cx| SelectState::new(SearchableVec::new(Vec::new()), None, window, cx));
        let subscription = cx.subscribe_in(&select, window, |this, _, event: &SelectEvent<Containers>, window, cx| {
            let SelectEvent::Confirm(Some(name)) = event else { return };
            let container = this.containers.iter().find(|c| &c.name == name).cloned();
            this.choose(container, window, cx);
        });

        let server = server_id.clone();
        let request = api::call(cx, move |c| async move {
            docker::get_containers_by_app_name_match(&c, &app_name, Some(app_type), server.as_deref()).await
        });
        cx.spawn_in(window, async move |this, cx| {
            let list = request.await.unwrap_or_default();
            this.update_in(cx, |this, window, cx| {
                this.loading = false;
                let label: SharedString = format!("Containers ({})", list.len()).into();
                let items = SearchableVec::new(vec![
                    SearchableGroup::new(label).items(list.iter().cloned().map(ContainerItem)),
                ]);
                this.select.update(cx, |s, cx| s.set_items(items, window, cx));
                this.containers = list;
                // `setContainerAppName(data[0]?.name)`
                let first = this.containers.first().cloned();
                this.choose(first, window, cx);
            })
            .ok();
        })
        .detach();

        Self {
            server_id,
            containers: Vec::new(),
            loading: true,
            select,
            selected: None,
            restarting: false,
            build,
            content: None,
            _subscription: subscription,
        }
    }

    fn choose(&mut self, container: Option<AppContainer>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(c) = &container {
            let name = c.name.clone();
            self.select.update(cx, |s, cx| s.set_selected_value(&name, window, cx));
        }
        // Outro `appName`: a monitorización empeza de cero.
        self.content = container.as_ref().map(|c| (self.build)(c.name.clone(), window, cx));
        self.selected = container;
        cx.notify();
    }

    fn restart(&mut self, cx: &mut Context<Self>) {
        let Some(container) = self.selected.clone() else { return };
        sonner::success(format!("Restarting container {}", container.name), None, cx);
        self.restarting = true;
        cx.notify();
        let server_id = self.server_id.clone();
        let request = api::call(cx, move |c| async move {
            docker::restart_container(&c, &container.container_id, server_id.as_deref()).await
        });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.restarting = false;
                if result.is_ok() {
                    sonner::success("Container restarted", None, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ComposeMonitoring {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let select: AnyElement = if self.loading {
            div()
                .flex()
                .flex_1()
                .h_10()
                .px_3()
                .gap_2()
                .items_center()
                .rounded_lg()
                .border_1()
                .border_color(color::input())
                .text_sm()
                .text_color(color::muted_foreground())
                .child("Loading...")
                .child(icon(Lucide::LoaderCircle))
                .into_any_element()
        } else {
            div()
                .flex_1()
                .min_w_0()
                .child(Select::new(&self.select).placeholder("Select a container"))
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .child(
                card_header()
                    .child(card_title("Monitoring").text_xl())
                    .child(description("Watch the usage of your compose")),
            )
            .child(
                card_content()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child("Select a container to watch the monitoring"),
                    )
                    .child(
                        div().flex().gap_4().child(select).child(
                            Button::new("restart-container")
                                .loading(self.restarting)
                                .on_click(cx.listener(|this, _, _, cx| this.restart(cx)))
                                .child("Restart"),
                        ),
                    )
                    .when_some(self.content.clone(), |el, content| el.child(content)),
            )
    }
}

/// `<ComposeFreeMonitoring appName serverId appType serviceId />`
pub fn compose_free_monitoring(
    app_name: String,
    app_type: &'static str,
    server_id: Option<String>,
    service_id: Option<String>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<ComposeMonitoring> {
    let build: Content = Rc::new(move |container_app_name, window, cx| {
        let service_id = service_id.clone();
        cx.new(|cx| ContainerFreeMonitoring::new(container_app_name, app_type, service_id, window, cx))
            .into()
    });
    cx.new(|cx| ComposeMonitoring::new(app_name, app_type, server_id, build, window, cx))
}
