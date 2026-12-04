//! `/dashboard/schedules` · `apps/dokploy/src/routes/dashboard/schedules.tsx`
//!
//! Dokploy redirixe a `/` se o membro non é owner/admin; aquí o menú xa o agocha
//! (`isEnabled`) e o servidor responde FORBIDDEN, que se mostra como lista baleira.

use std::rc::Rc;

use dokploy_api::schema::ScheduleType;
use gpui_kit::*;

use crate::components::dashboard::application::schedules::handle_schedules::Target;
use crate::components::dashboard::application::schedules::show_schedules::ShowSchedules;
use crate::components::compat_sst::server_filter::ServerFilter;
use crate::components::compat_sst::card;
use crate::globals::color;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    ServerFilter::view(
        Rc::new(|server_id, window, cx| cx.new(|cx| SchedulesPage::new(server_id, window, cx)).into()),
        window,
        cx,
    )
}

struct SchedulesPage {
    schedules: Entity<ShowSchedules>,
}

impl SchedulesPage {
    fn new(server_id: Option<String>, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let target = match server_id {
            Some(id) => Target { id, schedule_type: ScheduleType::Server },
            None => Target { id: "dokploy-server".into(), schedule_type: ScheduleType::DokployServer },
        };
        Self { schedules: cx.new(|cx| ShowSchedules::new(target, cx)) }
    }
}

impl Render for SchedulesPage {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // `<Card className="h-full bg-sidebar p-1.5 sm:p-2.5 rounded-xl w-full min-h-[45vh]">`
        card::card()
            .w_full()
            .bg(color::sidebar())
            .p_2p5()
            .min_h(window.viewport_size().height * 0.45)
            .child(self.schedules.clone())
    }
}
