//! ≈ `components/dashboard/application/preview-deployments/show-preview-deployments.tsx`:
//! lista das previews (unha por pull request) con logs, despregues, rebuild, dominio e borrar.

use std::collections::HashSet;
use std::time::Duration;

use dokploy_api::routers::preview_deployment;
use dokploy_api::schema::application::PreviewDeployment;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{add_preview_domain, show_preview_settings};
use crate::components::dashboard::application::application_query::{self, ApplicationQuery};
use crate::components::dashboard::application::deployments::show_deployments_modal;
use crate::components::dashboard::application::logs::show::ShowDockerLogs;
use crate::components::icons::data_tools_icons;
use crate::components::shared::date_tooltip::date_tooltip;
use crate::components::shared::dialog_action;
use crate::components::shared::status_tooltip::status_tooltip;
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon, trash_2};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::utils::api;

pub struct ShowPreviewDeployments {
    application_id: String,
    query: Entity<ApplicationQuery>,
    previews: Option<Vec<PreviewDeployment>>,
    deleting: HashSet<String>,
    _poll: Task<()>,
    _sub: Subscription,
}

impl ShowPreviewDeployments {
    pub fn new(application_id: String, cx: &mut Context<Self>) -> Self {
        let query = application_query::get(&application_id, cx);
        // `refetchInterval: 2000`
        let id = application_id.clone();
        let poll = cx.spawn(async move |this, cx| {
            loop {
                let id = id.clone();
                let Ok(request) = this.update(cx, |_, cx| {
                    api::call(cx, move |c| async move { preview_deployment::all(&c, &id).await })
                }) else {
                    break;
                };
                let result = request.await;
                if this
                    .update(cx, |this, cx| {
                        this.previews = Some(result.unwrap_or_default());
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
                cx.background_executor().timer(Duration::from_secs(2)).await;
            }
        });
        Self {
            _sub: cx.observe(&query, |_, _, cx| cx.notify()),
            application_id,
            query,
            previews: None,
            deleting: HashSet::new(),
            _poll: poll,
        }
    }

    fn delete(&mut self, id: String, cx: &mut Context<Self>) {
        self.deleting.insert(id.clone());
        cx.notify();
        let preview = id.clone();
        let request = api::call(cx, move |c| async move { preview_deployment::delete(&c, &preview).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.deleting.remove(&id);
                match result {
                    Ok(()) => {
                        if let Some(list) = this.previews.as_mut() {
                            list.retain(|p| p.preview_deployment_id != id);
                        }
                        sonner::success("Preview deployment deleted", None, cx);
                    }
                    Err(err) => {
                        sonner::error(format!("{err:#}"), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn redeploy(&mut self, id: String, cx: &mut Context<Self>) {
        let request = api::call(cx, move |c| async move { preview_deployment::redeploy(&c, &id).await });
        cx.spawn(async move |_, cx| {
            let result = request.await;
            cx.update(|cx| match result {
                Ok(()) => {
                    sonner::success("Preview deployment rebuild started", None, cx);
                }
                Err(_) => {
                    sonner::error("Error rebuilding preview deployment", cx);
                }
            });
        })
        .detach();
    }

    fn row(&self, index: usize, p: &PreviewDeployment, server_id: Option<String>, cx: &mut Context<Self>) -> AnyElement {
        let url = p
            .domain
            .as_ref()
            .map(|d| {
                format!(
                    "{}://{}{}",
                    if d.https { "https" } else { "http" },
                    d.host,
                    d.path.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| "/".into())
                )
            })
            .unwrap_or_else(|| "http://undefined/".into());
        let status = p.preview_status.clone().unwrap_or_default();
        let bar = match status.as_str() {
            "done" => color::green_500(),
            "running" => color::yellow_500(),
            _ => color::red_500(),
        };
        let weak = cx.entity().downgrade();
        let id = p.preview_deployment_id.clone();
        let pr_url = p.pull_request_url.clone().unwrap_or_default();
        let app_name = p.app_name.clone();
        let domain_id = p.domain.as_ref().map(|d| d.domain_id.clone());
        let open_url = url.clone();

        div()
            .relative()
            .overflow_hidden()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .child(div().absolute().left_0().top_0().w_1().h_full().bg(bar))
            .child(
                div()
                    .p_4()
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .justify_between()
                            .mb_3()
                            .child(
                                div()
                                    .flex()
                                    .items_start()
                                    .gap_3()
                                    .child(icon(Lucide::GitPullRequest).size_5().mt_1().text_color(color::muted_foreground()))
                                    .child(
                                        div()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .child(p.pull_request_title.clone().unwrap_or_default()),
                                            )
                                            .child(div().mt_1().text_sm().text_color(color::muted_foreground()).child(p.branch.clone())),
                                    ),
                            )
                            .child(
                                badge(BadgeVariant::Outline, "")
                                    .gap_2()
                                    .child(status_tooltip(("preview-status", index), p.preview_status.as_deref(), px(8.)))
                                    .when_some(p.created_at, |el, d| el.child(date_tooltip(("preview-date", index), "", d))),
                            ),
                    )
                    .child(
                        div()
                            .pl_8()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div()
                                    .id(("preview-url", index))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .h_10()
                                    .px_3()
                                    .rounded(radius::lg())
                                    .border_1()
                                    .border_color(color::input())
                                    .bg(color::alpha(color::input(), 0.3))
                                    .text_sm()
                                    .text_color(color::blue_500())
                                    .cursor_pointer()
                                    .on_click(move |_, _, cx| cx.open_url(&open_url))
                                    .child(div().truncate().child(url))
                                    .child(icon(Lucide::ExternalLink).text_color(rgb(0x99a1af))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap_2()
                                    .child(
                                        Button::new(("pull-request", index))
                                            .variant(Variant::Outline)
                                            .size(Size::Sm)
                                            .on_click(move |_, _, cx| cx.open_url(&pr_url))
                                            .child(data_tools_icons::github_icon())
                                            .child("Pull Request"),
                                    )
                                    .child({
                                        let (app_name, server_id) = (app_name.clone(), server_id.clone());
                                        Button::new(("preview-logs", index))
                                            .variant(Variant::Outline)
                                            .size(Size::Sm)
                                            .on_click(move |_, window, cx| {
                                                open_logs(app_name.clone(), server_id.clone(), window, cx)
                                            })
                                            .child(icon(Lucide::FileText))
                                            .child("Logs")
                                    })
                                    .child({
                                        let (id, server_id) = (id.clone(), server_id.clone());
                                        Button::new(("preview-deployments", index))
                                            .variant(Variant::Outline)
                                            .size(Size::Sm)
                                            .on_click(move |_, window, cx| {
                                                show_deployments_modal::open(
                                                    id.clone(),
                                                    "previewDeployment",
                                                    server_id.clone(),
                                                    window,
                                                    cx,
                                                )
                                            })
                                            .child(icon(Lucide::SquareStack))
                                            .child("Deployments")
                                    })
                                    .child({
                                        let (weak, id) = (weak.clone(), id.clone());
                                        div()
                                            .id(("rebuild-tooltip", index))
                                            .tooltip(|window, cx| {
                                                Tooltip::new("Rebuild the preview deployment without downloading new code")
                                                    .build(window, cx)
                                            })
                                            .child(
                                                Button::new(("preview-rebuild", index))
                                                    .variant(Variant::Outline)
                                                    .size(Size::Sm)
                                                    .loading(status == "running")
                                                    .on_click(move |_, window, cx| {
                                                        let (weak, id) = (weak.clone(), id.clone());
                                                        dialog_action::confirm(
                                                            window,
                                                            cx,
                                                            "Rebuild Preview Deployment",
                                                            "Are you sure you want to rebuild this preview deployment?",
                                                            move |_, cx| {
                                                                weak.update(cx, |this, cx| this.redeploy(id.clone(), cx)).ok();
                                                            },
                                                        );
                                                    })
                                                    .child(icon(Lucide::Hammer))
                                                    .child("Rebuild"),
                                            )
                                    })
                                    .child({
                                        let id = id.clone();
                                        Button::new(("preview-domain", index))
                                            .variant(Variant::Ghost)
                                            .size(Size::Sm)
                                            .on_click(move |_, window, cx| {
                                                add_preview_domain::open(id.clone(), domain_id.clone(), window, cx)
                                            })
                                            .child(icon(Lucide::SquarePen))
                                    })
                                    .child({
                                        let (weak, id) = (weak.clone(), id.clone());
                                        Button::new(("preview-delete", index))
                                            .variant(Variant::Ghost)
                                            .size(Size::Sm)
                                            .loading(self.deleting.contains(&id))
                                            .text_color(rgb(0xe7000b))
                                            .on_click(move |_, window, cx| {
                                                let (weak, id) = (weak.clone(), id.clone());
                                                dialog_action::confirm(
                                                    window,
                                                    cx,
                                                    "Delete Preview",
                                                    "Are you sure you want to delete this preview?",
                                                    move |_, cx| {
                                                        weak.update(cx, |this, cx| this.delete(id.clone(), cx)).ok();
                                                    },
                                                );
                                            })
                                            .child(trash_2())
                                    }),
                            ),
                    ),
            )
            .into_any_element()
    }
}

/// `ShowModalLogs`: os logs do contedor da preview nun diálogo.
fn open_logs(app_name: String, server_id: Option<String>, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| ShowDockerLogs::new(app_name, server_id, None, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w((window.viewport_size().width * 0.9).min(px(1280.)))
            .child(
                div()
                    .id("preview-logs-modal")
                    .max_h(window.viewport_size().height * 0.85)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}

impl Render for ShowPreviewDeployments {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let data = self.query.read(cx).data().cloned();
        let active = data.as_ref().is_some_and(|d| d.is_preview_deployments_active.unwrap_or(false));
        let server_id = data.as_ref().and_then(|d| d.server_id.clone());
        let id = self.application_id.clone();
        let configure = move || {
            let id = id.clone();
            Button::new("configure-previews")
                .variant(Variant::Outline)
                .on_click(move |_, window, cx| show_preview_settings::open(id.clone(), window, cx))
                .child(icon(Lucide::Settings2))
                .child("Configure")
        };

        let body = if active {
            let list: Vec<AnyElement> = match self.previews.clone() {
                None => vec![
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap_3()
                        .min_h(px(300.))
                        .child(icon(Lucide::LoaderCircle).size_5().text_color(color::muted_foreground()))
                        .child(div().text_base().text_color(color::muted_foreground()).child("Loading preview deployments..."))
                        .into_any_element(),
                ],
                Some(list) if list.is_empty() => vec![
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_3()
                        .min_h(px(300.))
                        .child(icon(Lucide::SquareStack).size_8().text_color(color::muted_foreground()))
                        .child(div().text_base().text_color(color::muted_foreground()).child("No preview deployments found"))
                        .into_any_element(),
                ],
                Some(list) => list
                    .iter()
                    .enumerate()
                    .map(|(i, p)| self.row(i, p, server_id.clone(), cx))
                    .collect(),
            };
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(div().text_sm().child(
                    "Preview deployments are a way to test your application before it is deployed to production. It will create a new deployment for each pull request you create.",
                ))
                .child(div().flex().flex_col().gap_4().children(list))
        } else {
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .pt_10()
                .child(icon(Lucide::SquareStack).size_8().text_color(color::muted_foreground()))
                .child(
                    div()
                        .text_base()
                        .text_color(color::muted_foreground())
                        .child("Preview deployments are disabled for this application, please enable it"),
                )
                .child(configure())
        };

        card::card()
            .bg(color::background())
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .p_6()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().text_xl().font_weight(FontWeight::MEDIUM).child("Preview Deployments"))
                            .child(card::description("See all the preview deployments")),
                    )
                    .when(active, |el| el.child(configure())),
            )
            .child(card::card_content().child(body))
    }
}
