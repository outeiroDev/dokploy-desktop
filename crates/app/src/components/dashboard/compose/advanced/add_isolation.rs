//! ≈ `components/dashboard/compose/advanced/add-isolation.tsx` (`IsolatedDeploymentTab`):
//! tarxeta "Enable Isolated Deployment" (obsoleta en Dokploy) co interruptor e a
//! previsualización do compose illado.

use dokploy_api::routers::compose;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::advanced::form;
use crate::components::dashboard::application::form::switch_row;
use crate::components::dashboard::compose::compose_query::{self, ComposeQuery};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::utils::api;

pub struct IsolatedDeploymentTab {
    compose_id: String,
    query: Entity<ComposeQuery>,
    isolated_deployment: bool,
    loaded: Option<bool>,
    submitting: bool,
    preview_loading: bool,
    /// Erro de `compose.isolatedDeployment` (`isError && error.message`).
    error: Option<String>,
    _sub: Subscription,
}

impl IsolatedDeploymentTab {
    pub fn new(compose_id: String, cx: &mut Context<Self>) -> Self {
        let query = compose_query::get(&compose_id, cx);
        let mut this = Self {
            _sub: cx.observe(&query, |this, _, cx| this.reset(cx)),
            compose_id,
            query,
            isolated_deployment: false,
            loaded: None,
            submitting: false,
            preview_loading: false,
            error: None,
        };
        this.reset(cx);
        this
    }

    /// `form.reset({ isolatedDeployment: data?.isolatedDeployment || false })`
    fn reset(&mut self, cx: &mut Context<Self>) {
        let Some(saved) = self.query.read(cx).data().map(|d| d.isolated_deployment.unwrap_or(false)) else {
            return;
        };
        if self.loaded != Some(saved) {
            self.isolated_deployment = saved;
            self.loaded = Some(saved);
        }
        cx.notify();
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.submitting {
            return;
        }
        self.submitting = true;
        cx.notify();
        let input = serde_json::json!({
            "composeId": self.compose_id,
            "isolatedDeployment": self.isolated_deployment,
        });
        let request = api::call(cx, move |c| async move { compose::update(&c, &input).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.submitting = false;
                match result {
                    Ok(()) => {
                        compose_query::refetch(&this.query, cx);
                        sonner::success("Compose updated", None, cx);
                    }
                    Err(_) => {
                        sonner::error("Error updating the compose", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `generatePreview`: abre o diálogo e pide `compose.isolatedDeployment({ suffix: appName })`.
    fn generate_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let suffix = self.query.read(cx).data().map(|d| d.app_name.clone()).unwrap_or_default();
        let preview = cx.new(|cx| Preview {
            editor: cx.new(|cx| EditorState::new(window, cx).language("yaml").line_number(true)),
            loading: true,
        });
        let dialog_preview = preview.clone();
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .w(px(1152.))
                .title(form::dialog_title(
                    "Isolated Deployment Preview",
                    Some("Preview of the compose file with isolated deployment configuration".into()),
                ))
                .child(dialog_preview.clone())
        });
        self.preview_loading = true;
        self.error = None;
        cx.notify();
        let id = self.compose_id.clone();
        let request = api::call(cx, move |c| async move { compose::isolated_deployment(&c, &id, &suffix).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.preview_loading = false;
                match result {
                    Ok(yaml) => {
                        preview.update(cx, |p, cx| {
                            p.loading = false;
                            p.editor.update(cx, |e, cx| e.set_value(yaml, window, cx));
                            cx.notify();
                        });
                    }
                    Err(err) => {
                        this.error = Some(form::error_message(&err));
                        sonner::error("Error generating preview", cx);
                        window.close_dialog(cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// Contido do diálogo "Isolated Deployment Preview".
struct Preview {
    editor: Entity<EditorState>,
    loading: bool,
}

impl Render for Preview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if self.loading {
            return div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .py_12()
                .gap_4()
                .child(icon(Lucide::LoaderCircle).size_8().text_color(color::muted_foreground()))
                .child(div().text_color(color::muted_foreground()).child("Generating compose preview..."));
        }
        div().flex().flex_col().gap_4().child(
            div()
                .h(px(560.))
                .rounded(radius::md())
                .font_family("monospace")
                .child(Editor::new(&self.editor).h_full().disabled(true)),
        )
    }
}

impl Render for IsolatedDeploymentTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let app_name = self.query.read(cx).data().map(|d| d.app_name.clone()).unwrap_or_default();
        let isolated = self.isolated_deployment;

        let description = div()
            .flex()
            .flex_col()
            .gap_1p5()
            .child("Configure isolated deployment to the compose file.")
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .text_sm()
                    .text_color(color::muted_foreground())
                    .child(
                        "This feature creates an isolated environment for your deployment by adding unique prefixes to all resources. It establishes a dedicated network based on your compose file's name, ensuring your services run in isolation. This prevents conflicts when running multiple instances of the same template or services with identical names.",
                    )
                    .child(
                        div()
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .mb_2()
                                    .child("Resources that will be isolated:"),
                            )
                            .child(div().child("• Docker networks")),
                    ),
            );

        form::card()
            .child(
                card::card_header().child(form::header_text(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child("Enable Isolated Deployment")
                        .child(badge(BadgeVariant::Yellow, "Deprecated")),
                    description,
                )),
            )
            .child(
                card::card_content().child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(alert_block(
                            AlertType::Warning,
                            "Isolated deployment is deprecated. Use the Networks section above to attach networks per service and detach them from dokploy-network \u{2014} it is declarative and does not break on restarts.",
                        ))
                        .when_some(self.error.clone(), |el, e| {
                            el.child(alert_block(AlertType::Error, e.clone())).child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_4()
                                    .p_2()
                                    .rounded(radius::lg())
                                    .bg(color::red_950())
                                    .child(icon(Lucide::TriangleAlert).text_color(color::red_400()))
                                    .child(div().text_sm().text_color(color::red_400()).child(e)),
                            )
                        })
                        .child(
                            div().mt_4().child(switch_row(
                                "compose-isolated-deployment",
                                format!("Enable Isolated Deployment ({app_name})"),
                                "Enable isolated deployment to the compose file.",
                                isolated,
                                false,
                                cx.listener(move |this, _, _, cx| {
                                    this.isolated_deployment = !isolated;
                                    cx.notify();
                                }),
                            )),
                        )
                        .child(
                            form::footer().child(
                                Button::new("save-isolated-deployment")
                                    .loading(self.submitting)
                                    .on_click(cx.listener(|this, _, _, cx| this.submit(cx)))
                                    .child("Save"),
                            ),
                        )
                        .child(
                            form::footer().child(
                                Button::new("preview-isolated-deployment")
                                    .variant(Variant::Secondary)
                                    .loading(self.preview_loading)
                                    .on_click(cx.listener(|this, _, window, cx| this.generate_preview(window, cx)))
                                    .child("Preview Compose"),
                            ),
                        ),
                ),
            )
    }
}
