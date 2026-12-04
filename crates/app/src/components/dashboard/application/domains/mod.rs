//! ≈ `components/dashboard/application/domains`: pestana "Domains" de application e compose
//! (`<ShowDomains id type />`).

pub mod columns;
pub mod compose_services;
pub mod dns_helper_modal;
pub mod handle_domain;
pub mod handle_forward_auth;
pub mod redeploy_hint;
pub mod show_domains;

use gpui_kit::*;

use crate::router::Route;

/// Monta a pestana para o servizo da ruta (`Route::Service { kind, service_id, .. }`).
/// `kind` compose usa `domain.byComposeId`; calquera outro, `domain.byApplicationId`.
pub fn tab(route: &Route, window: &mut Window, cx: &mut App) -> AnyView {
    let Route::Service { kind, service_id, .. } = route else {
        unreachable!("a pestana Domains só se monta en rutas de servizo")
    };
    let (kind, id) = (*kind, service_id.clone());
    // `<div className="flex flex-col gap-4 pt-2.5">`
    cx.new(|cx| TabView {
        content: cx.new(|cx| show_domains::ShowDomains::new(kind, id, window, cx)),
    })
    .into()
}

struct TabView {
    content: Entity<show_domains::ShowDomains>,
}

impl Render for TabView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().gap_4().pt_2p5().w_full().child(self.content.clone())
    }
}
