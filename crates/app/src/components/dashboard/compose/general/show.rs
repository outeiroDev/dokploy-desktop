//! ≈ `components/dashboard/compose/general/show.tsx`: tarxeta "Deploy Settings"
//! (co tipo Compose/Stack e as accións) e debaixo `ShowProviderFormCompose`.

use gpui_kit::*;

use super::actions::ComposeActions;
use super::generic::show::ShowProviderFormCompose;
use crate::components::dashboard::compose::compose_query::{self, ComposeQuery};
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::card;
use crate::globals::color;
use crate::router::Route;

pub struct ShowGeneralCompose {
    query: Entity<ComposeQuery>,
    actions: Entity<ComposeActions>,
    provider: Entity<ShowProviderFormCompose>,
    _sub: Subscription,
}

impl ShowGeneralCompose {
    pub fn new(route: Route, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let Route::Service { service_id, .. } = &route else {
            unreachable!("pestana de servizo")
        };
        let compose_id = service_id.clone();
        let query = compose_query::get(&compose_id, cx);
        let actions = cx.new(|cx| ComposeActions::new(route.clone(), compose_id.clone(), cx));
        let provider = cx.new(|cx| ShowProviderFormCompose::new(compose_id, window, cx));
        Self {
            _sub: cx.observe(&query, |_, _, cx| cx.notify()),
            query,
            actions,
            provider,
        }
    }
}

impl Render for ShowGeneralCompose {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // `data?.composeType === "docker-compose" ? "Compose" : "Stack"`
        let kind = match self.query.read(cx).data().and_then(|d| d.compose_type.as_deref()) {
            Some("docker-compose") => "Compose",
            _ => "Stack",
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                card::card()
                    .bg(color::background())
                    .child(
                        card::card_header()
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .justify_between()
                                    .gap_2()
                                    .child(div().text_xl().font_weight(FontWeight::MEDIUM).child("Deploy Settings"))
                                    .child(badge(BadgeVariant::Default, kind)),
                            )
                            .child(card::description("Create a compose file to deploy your compose")),
                    )
                    .child(card::card_content().flex().flex_col().flex_wrap().gap_4().child(self.actions.clone())),
            )
            .child(self.provider.clone())
    }
}
