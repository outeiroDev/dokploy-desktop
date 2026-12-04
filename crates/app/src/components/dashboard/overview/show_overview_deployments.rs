//! ≈ `components/dashboard/overview/show-overview-deployments.tsx` (`ShowOverviewDeployments`).
//!
//! Subpestanas `deployments` (táboa centralizada con busca e filtros) e `queue`.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::deployments::show_deployments_table::{Filters, ShowDeploymentsTable};
use crate::components::dashboard::deployments::show_queue_table::ShowQueueTable;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::select::Select;
use crate::components::ui::{card, tabs};
use crate::globals::{color, radius};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Subtab {
    Deployments,
    Queue,
}

pub struct ShowOverviewDeployments {
    subtab: Subtab,
    search: Entity<InputState>,
    status: Entity<Select>,
    kind: Entity<Select>,
    table: Entity<ShowDeploymentsTable>,
    /// A cola só se monta (e consulta) ao abrir a súa pestana, como `TabsContent`.
    queue: Option<Entity<ShowQueueTable>>,
}

impl ShowOverviewDeployments {
    /// `subtab`: o `?subtab=` (`queue`); calquera outro valor é `deployments`.
    pub fn new(subtab: Option<&str>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Search by name, project, environment, server...")
        });
        let status = cx.new(|_| {
            Select::new("all", 140.).placeholder("Status").options([
                ("all", "All statuses"),
                ("running", "Running"),
                ("done", "Done"),
                ("error", "Error"),
                ("cancelled", "Cancelled"),
            ])
        });
        let kind = cx.new(|_| {
            Select::new("all", 140.).placeholder("Type").options([
                ("all", "All types"),
                ("application", "Application"),
                ("compose", "Compose"),
            ])
        });
        let filters = Filters {
            search: search.clone(),
            status: status.clone(),
            kind: kind.clone(),
        };
        let table = cx.new(|cx| ShowDeploymentsTable::new(filters, window, cx));
        let mut this = Self {
            subtab: Subtab::Deployments,
            search,
            status,
            kind,
            table,
            queue: None,
        };
        if subtab == Some("queue") {
            this.set_subtab(Subtab::Queue, cx);
        }
        this
    }

    fn set_subtab(&mut self, subtab: Subtab, cx: &mut Context<Self>) {
        self.subtab = subtab;
        if subtab == Subtab::Queue && self.queue.is_none() {
            self.queue = Some(cx.new(ShowQueueTable::new));
        }
        cx.notify();
    }
}

impl Render for ShowOverviewDeployments {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let wide = f32::from(viewport.width) >= 1024.;
        let subtab = self.subtab;

        let list = tabs::list()
            .child(tabs::trigger(
                "subtab-deployments",
                "Deployments",
                subtab == Subtab::Deployments,
                cx.listener(|this, _, _, cx| this.set_subtab(Subtab::Deployments, cx)),
            ))
            .child(tabs::trigger(
                "subtab-queue",
                "Queue",
                subtab == Subtab::Queue,
                cx.listener(|this, _, _, cx| this.set_subtab(Subtab::Queue, cx)),
            ));

        let filters = (subtab == Subtab::Deployments).then(|| {
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .when(wide, |el| el.ml_auto())
                // `max-w-xs`
                .child(Input::new(&self.search).w(px(320.)).h(px(40.)).rounded(radius::lg()))
                .child(self.status.clone())
                .child(self.kind.clone())
        });

        let content = match subtab {
            Subtab::Deployments => self.table.clone().into_any_element(),
            Subtab::Queue => self
                .queue
                .clone()
                .map_or_else(|| div().into_any_element(), IntoElement::into_any_element),
        };

        // `<Card className="h-full bg-sidebar p-2.5 rounded-xl min-h-[45vh]">`
        card::sidebar_card().min_h(viewport.height * 0.45).child(
            card::inner().h_full().child(
                // `CardHeader`: `grid gap-1.5 p-6`
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .p_6()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .child(icon(Lucide::SquareStack).size_5())
                            .child("Deployments"),
                    )
                    .child(card::description("All application and compose deployments in one place."))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .w_full()
                            .min_w_0()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .gap_x_3()
                                    .gap_y_4()
                                    .mt_2()
                                    .when(wide, |el| el.flex_row().items_center())
                                    .when(!wide, |el| el.flex_col())
                                    .child(list)
                                    .children(filters),
                            )
                            .child(div().pt_4().min_w_0().text_color(color::foreground()).child(content)),
                    ),
            ),
        )
    }
}
