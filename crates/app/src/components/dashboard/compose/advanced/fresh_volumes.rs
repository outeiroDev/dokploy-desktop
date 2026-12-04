//! ≈ `components/dashboard/compose/advanced/fresh-volumes.tsx`: "Danger Zone" con
//! "Deploy with Fresh Volumes" (borra os volumes e redespliega, confirmando co nome).
//! Só para `docker-compose` e con permiso `deployment.create`.

use dokploy_api::routers::compose;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::advanced::form;
use crate::components::dashboard::compose::compose_query::{self, ComposeQuery};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::router::{self, Route};
use crate::utils::{api, session};

pub struct FreshVolumes {
    route: Route,
    compose_id: String,
    query: Entity<ComposeQuery>,
    pending: Entity<bool>,
    _subs: Vec<Subscription>,
}

impl FreshVolumes {
    pub fn new(route: Route, compose_id: String, cx: &mut Context<Self>) -> Self {
        let query = compose_query::get(&compose_id, cx);
        let pending = cx.new(|_| false);
        Self {
            _subs: vec![
                cx.observe(&query, |_, _, cx| cx.notify()),
                cx.observe(&pending, |_, _, cx| cx.notify()),
                cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
            ],
            route,
            compose_id,
            query,
            pending,
        }
    }

    fn open(&self, window: &mut Window, cx: &mut Context<Self>) {
        let mut route = self.route.clone();
        if let Route::Service { tab, .. } = &mut route {
            *tab = Some("deployments".into());
        }
        let view = cx.new(|cx| Confirm {
            compose_id: self.compose_id.clone(),
            query: self.query.clone(),
            pending: self.pending.clone(),
            route,
            confirm_name: form::input_state("Enter compose name to confirm", window, cx),
            error: None,
            _sub: cx.observe(&self.query, |_, _, cx| cx.notify()),
        });
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .w(px(512.))
                .title(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_lg()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(icon(Lucide::TriangleAlert).size_5().text_color(color::destructive()))
                        .child("Are you absolutely sure?"),
                )
                .child(view.clone())
        });
    }
}

impl Render for FreshVolumes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let can_deploy = session::session(cx).read(cx).permissions.can("deployment", "create");
        let is_compose = self.query.read(cx).data().and_then(|d| d.compose_type.as_deref()) == Some("docker-compose");
        // `if (!canDeploy || data?.composeType !== "docker-compose") return null;`
        if !can_deploy || !is_compose {
            return div().into_any_element();
        }
        let pending = *self.pending.read(cx);
        // `<Card className="bg-background border-destructive/50">`
        form::card()
            .border_color(color::alpha(color::destructive(), 0.5))
            .child(
                card::card_header().child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xl()
                        .font_weight(FontWeight::MEDIUM)
                        .child(icon(Lucide::TriangleAlert).size_5().text_color(color::destructive()))
                        .child("Danger Zone"),
                ),
            )
            .child(
                card::card_content().child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(div().text_base().font_weight(FontWeight::SEMIBOLD).child("Deploy with Fresh Volumes"))
                                .child(card::description(
                                    "Permanently wipes every volume of this compose and redeploys it from a clean state. All persistent data (databases, uploads, caches) will be lost.",
                                )),
                        )
                        .child(
                            div()
                                .id("fresh-volumes-trigger")
                                .w_full()
                                .text_color(color::destructive())
                                .child(
                                    Button::new("fresh-volumes-open")
                                        .variant(Variant::Outline)
                                        .full_width()
                                        .loading(pending)
                                        .on_click(cx.listener(|this, _, window, cx| this.open(window, cx)))
                                        .child(icon(Lucide::HardDriveDownload).mr_2().text_color(color::destructive()))
                                        .child(div().text_color(color::destructive()).child("Deploy with Fresh Volumes")),
                                ),
                        ),
                ),
            )
            .into_any_element()
    }
}

/// Contido do diálogo de confirmación.
struct Confirm {
    compose_id: String,
    query: Entity<ComposeQuery>,
    pending: Entity<bool>,
    route: Route,
    confirm_name: Entity<InputState>,
    error: Option<String>,
    _sub: Subscription,
}

impl Confirm {
    /// `` `${data?.name}/${data?.appName}` ``
    fn expected(&self, cx: &App) -> String {
        let data = self.query.read(cx).data();
        format!(
            "{}/{}",
            data.map_or("undefined", |d| d.name.as_str()),
            data.map_or("undefined", |d| d.app_name.as_str())
        )
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if *self.pending.read(cx) {
            return;
        }
        let value = form::value(&self.confirm_name, cx);
        if value.is_empty() {
            self.error = Some("Compose name is required".into());
            cx.notify();
            return;
        }
        let expected = self.expected(cx);
        if value != expected {
            self.error = Some(format!("Compose name must match \"{expected}\""));
            cx.notify();
            return;
        }
        self.error = None;
        self.pending.update(cx, |p, cx| {
            *p = true;
            cx.notify();
        });
        let id = self.compose_id.clone();
        let request = api::call(cx, move |c| async move { compose::deploy_fresh_volumes(&c, &id).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending.update(cx, |p, cx| {
                    *p = false;
                    cx.notify();
                });
                match result {
                    Ok(()) => {
                        sonner::success("Compose deployed with fresh volumes", None, cx);
                        window.close_dialog(cx);
                        compose_query::refetch(&this.query, cx);
                        router::navigate(this.route.clone(), window, cx);
                    }
                    Err(_) => {
                        sonner::error("Error deploying compose", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for Confirm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let expected = self.expected(cx);
        let can_copy = self.query.read(cx).data().is_some_and(|d| !d.name.is_empty() && !d.app_name.is_empty());
        let running = self.query.read(cx).data().is_some_and(|d| d.compose_status.as_deref() == Some("running"));
        let pending = *self.pending.read(cx);
        let copy_value = expected.clone();

        div()
            .flex()
            .flex_col()
            .gap_4()
            // `DialogDescription`
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .text_sm()
                    .text_color(color::muted_foreground())
                    .child("This action will:")
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child("• Stop the current compose")
                            .child("• Delete all volumes and their data")
                            .child("• Redeploy the compose with empty volumes"),
                    )
                    .child(
                        div()
                            .mt_4()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(color::destructive())
                            .child("This action cannot be undone."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child("To confirm, type")
                            .child(
                                div()
                                    .id("copy-fresh-volumes-name")
                                    .cursor_pointer()
                                    .on_click(move |_, _, cx| {
                                        if can_copy {
                                            cx.write_to_clipboard(ClipboardItem::new_string(copy_value.clone()));
                                            sonner::success("Copied to clipboard. Be careful!", None, cx);
                                        }
                                    })
                                    .child(
                                        badge(BadgeVariant::Outline, expected)
                                            .p_2()
                                            .rounded(radius::md())
                                            .mx_1()
                                            .child(icon(Lucide::Copy).ml_1().text_color(color::muted_foreground())),
                                    ),
                            )
                            .child("in the box below:"),
                    )
                    .child(form::input(&self.confirm_name))
                    .when_some(self.error.clone(), |el, e| el.child(form::message(e))),
            )
            .when(running, |el| {
                el.child(alert_block(
                    AlertType::Warning,
                    "Cannot deploy with fresh volumes while a deployment is running. Please wait for it to finish and then try again.",
                ))
            })
            .child(
                form::footer()
                    .child(
                        Button::new("fresh-volumes-cancel")
                            .variant(Variant::Secondary)
                            .on_click(|_, window, cx| window.close_dialog(cx))
                            .child("Cancel"),
                    )
                    .child(
                        Button::new("fresh-volumes-confirm")
                            .variant(Variant::Destructive)
                            .loading(pending)
                            .disabled(running)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .child("Wipe volumes and deploy"),
                    ),
            )
    }
}
