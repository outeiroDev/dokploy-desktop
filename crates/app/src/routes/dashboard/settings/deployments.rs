//! `/dashboard/settings/deployments` · `apps/dokploy/src/routes/dashboard/settings/deployments.tsx`
//!
//! `beforeLoad`: un `member` e Dokploy Cloud van a Profile (os builds simultáneos só
//! existen en self-hosted). A páxina pinta un `BuildsConcurrency` para o servidor de
//! Dokploy e outro por cada servidor remoto (`api.server.all`).

use dokploy_api::routers::server;
use gpui_kit::*;

use crate::components::dashboard::settings::servers::actions::builds_concurrency::BuildsConcurrency;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::card;
use crate::globals::{color, radius};
use crate::utils::{api, session};

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    let (is_cloud, member) = {
        let s = session::session(cx).read(cx);
        (s.is_cloud, s.auth.as_ref().is_some_and(|m| m.role == "member"))
    };
    if is_cloud || member {
        return super::profile::page(window, cx);
    }
    cx.new(|cx| Page::new(window, cx)).into()
}

struct Page {
    local: Entity<BuildsConcurrency>,
    /// `api.server.all` (`None` mentres carga).
    servers: Option<Vec<Entity<BuildsConcurrency>>>,
}

impl Page {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let request = api::call(cx, |c| async move { server::all(&c).await });
        cx.spawn_in(window, async move |this, cx| {
            let servers = request.await.unwrap_or_default();
            this.update_in(cx, |this, window, cx| {
                this.servers = Some(
                    servers
                        .into_iter()
                        .map(|s| {
                            let label = Some(s.name.into());
                            cx.new(|cx| BuildsConcurrency::new(Some(s.server_id), label, window, cx))
                        })
                        .collect(),
                );
                cx.notify();
            })
            .ok();
        })
        .detach();
        Self {
            local: cx.new(|cx| BuildsConcurrency::new(None, None, window, cx)),
            servers: None,
        }
    }
}

/// `<p className="text-sm font-medium text-muted-foreground">`
fn section_label(text: &'static str) -> Div {
    div().text_sm().font_weight(FontWeight::MEDIUM).text_color(color::muted_foreground()).child(text)
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let remote = match &self.servers {
            Some(servers) if !servers.is_empty() => {
                div().flex().flex_col().gap_3().children(servers.iter().cloned()).into_any_element()
            }
            Some(_) => div()
                .text_sm()
                .text_color(color::muted_foreground())
                .rounded(radius::lg())
                .border_1()
                .border_dashed()
                .border_color(color::border())
                .p_4()
                .text_center()
                .child("No remote servers added yet.")
                .into_any_element(),
            None => div().into_any_element(),
        };
        let content = div()
            .flex()
            .flex_col()
            .child(
                card::card_header()
                    .child(card::title_xl("Concurrent Builds"))
                    .child(card::description(
                        "Configure how many deployments can build at the same time on each server. Builds of the same service are always serialized.",
                    )),
            )
            .child(
                card::card_content()
                    .flex()
                    .flex_col()
                    .gap_6()
                    .child(alert_block(
                        AlertType::Warning,
                        "Running multiple builds at once increases CPU, memory and disk usage on each server. Each concurrent build runs its own builder and image build, so set this based on the resources the machine can handle — too high a value can exhaust memory and make deployments fail.",
                    ))
                    .child(div().flex().flex_col().gap_2().child(section_label("Dokploy Server")).child(self.local.clone()))
                    .child(div().flex().flex_col().gap_2().child(section_label("Remote Servers")).child(remote)),
            );
        // `<div className="h-full rounded-xl max-w-5xl mx-auto flex flex-col gap-4">`
        div().w_full().child(
            div()
                .flex()
                .flex_col()
                .gap_4()
                .w_full()
                .max_w(px(1024.))
                .mx_auto()
                .child(card::page_shell(content)),
        )
    }
}
