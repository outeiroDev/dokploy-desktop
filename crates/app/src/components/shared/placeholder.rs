//! Páxina pendente de portar: mostra de que compoñentes de Dokploy sae e
//! permite abrila na web mentres tanto.

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _};
use gpui_kit::*;

use crate::router::Route;
use crate::utils::api;

/// Prefixo dos compoñentes no repo de Dokploy.
pub const DOKPLOY_COMPONENTS: &str = "apps/dokploy/src/components/";

pub struct Placeholder {
    route: Route,
    port_from: &'static [&'static str],
}

impl Placeholder {
    /// `port_from`: carpetas relativas a `apps/dokploy/src/components/`.
    pub fn view(route: Route, port_from: &'static [&'static str], cx: &mut App) -> AnyView {
        cx.new(|_| Self { route, port_from }).into()
    }
}

impl Render for Placeholder {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let path = self.route.path();
        let url = format!("{}{path}", api::base_url(cx));
        div()
            .v_flex()
            .gap_4()
            .p_6()
            .child(div().text_xl().font_semibold().child(self.route.title()))
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("Pendente de portar · {path}")),
            )
            .child(pending_from(self.port_from, cx))
            .child(
                Button::new("open-web")
                    .small()
                    .outline()
                    .icon(IconName::ExternalLink)
                    .label("Abrir na web")
                    .on_click(move |_, _, cx| cx.open_url(&url)),
            )
    }
}

/// Lista de carpetas de Dokploy das que se porta unha páxina ou pestana.
pub fn pending_from(port_from: &[&str], cx: &App) -> impl IntoElement {
    div()
        .v_flex()
        .gap_1()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child("Portar dende:")
        .children(
            port_from
                .iter()
                .map(|p| div().font_family("monospace").child(format!("{DOKPLOY_COMPONENTS}{p}"))),
        )
}
