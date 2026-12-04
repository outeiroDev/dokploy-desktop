//! `/dashboard/sandboxes` · `apps/dokploy/src/routes/dashboard/sandboxes/index.tsx`

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::sandbox::add_sandbox;
use crate::components::dashboard::sandbox::show_sandboxes::ShowSandboxes;
use crate::components::compat_sst::server_filter::ServerFilter;
use crate::components::compat_sst::card;
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::color;
use crate::utils::session;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    ServerFilter::view(
        Rc::new(|server_id, _, cx| cx.new(|cx| SandboxesPage::new(server_id, cx)).into()),
        window,
        cx,
    )
}

struct SandboxesPage {
    server_id: Option<String>,
    list: Entity<ShowSandboxes>,
    _session: Subscription,
}

impl SandboxesPage {
    fn new(server_id: Option<String>, cx: &mut Context<Self>) -> Self {
        let id = server_id.clone();
        Self {
            server_id,
            list: cx.new(|cx| ShowSandboxes::new(id, cx)),
            _session: cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
        }
    }
}

impl Render for SandboxesPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let can_create = session::session(cx).read(cx).permissions.can("sandbox", "create");
        div().pb_10().child(card::page(
            div()
                .flex()
                .flex_col()
                .child(
                    card::header()
                        .flex_row()
                        .flex_wrap()
                        .justify_between()
                        .items_center()
                        .gap_4()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(card::title(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(icon(Lucide::Box).size_6().text_color(color::muted_foreground()))
                                        .child("Sandboxes"),
                                ))
                                .child(card::description("Ephemeral containers for agents and automations.")),
                        )
                        .when(can_create, |el| el.child(add_sandbox::button(self.server_id.clone()))),
                )
                .child(
                    div()
                        .py_8()
                        .px_6()
                        .border_t_1()
                        .border_color(color::border())
                        .child(self.list.clone()),
                ),
        ))
    }
}
