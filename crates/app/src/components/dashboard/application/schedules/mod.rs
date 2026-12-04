//! ≈ `components/dashboard/application/schedules`

pub mod handle_schedules;
pub mod show_schedules;
pub mod timezones;

use dokploy_api::schema::{ScheduleType, ServiceKind};
use gpui_kit::*;

use crate::router::Route;

/// Monta a pestana "Schedules" para o servizo da ruta (`<ShowSchedules id scheduleType />`):
/// `scheduleType` é `compose` nos compose e `application` no resto.
pub fn tab(route: &Route, _window: &mut Window, cx: &mut App) -> AnyView {
    let Route::Service { kind, service_id, .. } = route else {
        unreachable!("a pestana Schedules só se monta en rutas de servizo")
    };
    let schedule_type = if *kind == ServiceKind::Compose { ScheduleType::Compose } else { ScheduleType::Application };
    let target = handle_schedules::Target { id: service_id.clone(), schedule_type };
    cx.new(|cx| TabView {
        content: cx.new(|cx| show_schedules::ShowSchedules::new(target, cx)),
    })
    .into()
}

struct TabView {
    content: Entity<show_schedules::ShowSchedules>,
}

impl Render for TabView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // `<div className="flex flex-col gap-4 pt-2.5">`
        div().flex().flex_col().gap_4().pt_2p5().w_full().child(self.content.clone())
    }
}
