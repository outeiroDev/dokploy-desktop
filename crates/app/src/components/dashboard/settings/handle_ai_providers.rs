//! ≈ `components/dashboard/settings/handle-ai-providers.tsx`: diálogo "Custom AI Providers"
//! (lista de nome + URL que substitúe os presets de `handle-ai.tsx`).

use dokploy_api::routers::ai;
use dokploy_api::schema::ai::AiCustomProvider;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::handle_ai::is_url;
use crate::components::dashboard::settings::servers::ui;
use crate::components::dashboard::shared::form;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{self, Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::color;
use crate::utils::api;

/// Erros de zod dunha fila (`providers.<i>.name`, `providers.<i>.apiUrl`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RowErrors {
    pub name: Option<&'static str>,
    pub api_url: Option<&'static str>,
}

impl RowErrors {
    fn is_empty(&self) -> bool {
        self.name.is_none() && self.api_url.is_none()
    }
}

/// `aiCustomProviderSchema` aplicado a cada fila.
pub fn validate(providers: &[AiCustomProvider]) -> Vec<RowErrors> {
    providers
        .iter()
        .map(|p| RowErrors {
            name: p.name.is_empty().then_some("Name is required"),
            api_url: (!is_url(&p.api_url)).then_some("Please enter a valid URL"),
        })
        .collect()
}

pub fn open(window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| HandleAiProviders::new(window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(576.))
            .title(ui::dialog_header(
                "Custom AI Providers",
                Some(
                    "Define your own AI providers, like an internal LLM platform. When at least one is defined, only these providers can be used in AI configurations.",
                ),
            ))
            .child(view.clone())
    });
}

struct Row {
    name: Entity<InputState>,
    api_url: Entity<InputState>,
}

pub struct HandleAiProviders {
    rows: Vec<Row>,
    errors: Vec<RowErrors>,
    pending: bool,
}

impl HandleAiProviders {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // `form.reset({ providers: providers ?? [] })` ao abrir.
        let request = api::call(cx, |c| async move { ai::get_custom_providers(&c).await });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(providers) = request.await {
                this.update_in(cx, |this, window, cx| {
                    this.rows = providers.into_iter().map(|p| Self::row(Some(p), window, cx)).collect();
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
        Self {
            rows: Vec::new(),
            errors: Vec::new(),
            pending: false,
        }
    }

    fn row(provider: Option<AiCustomProvider>, window: &mut Window, cx: &mut App) -> Row {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Internal LLM"));
        let api_url = cx.new(|cx| InputState::new(window, cx).placeholder("https://llm.internal.company/v1"));
        if let Some(p) = provider {
            name.update(cx, |s, cx| s.set_value(p.name, window, cx));
            api_url.update(cx, |s, cx| s.set_value(p.api_url, window, cx));
        }
        Row { name, api_url }
    }

    fn values(&self, cx: &App) -> Vec<AiCustomProvider> {
        self.rows
            .iter()
            .map(|r| AiCustomProvider {
                name: form::value(&r.name, cx),
                api_url: form::value(&r.api_url, cx),
            })
            .collect()
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let providers = self.values(cx);
        self.errors = validate(&providers);
        if self.errors.iter().any(|e| !e.is_empty()) {
            cx.notify();
            return;
        }
        self.errors.clear();
        self.pending = true;
        let request = api::call(cx, move |c| async move { ai::save_custom_providers(&c, &providers).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Custom providers saved successfully", None, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        sonner::error_with("Failed to save custom providers", Some(ui::message(&err)), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
}

impl Render for HandleAiProviders {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.rows.iter().enumerate().map(|(i, row)| {
            let errors = self.errors.get(i).cloned().unwrap_or_default();
            div()
                .flex()
                .gap_2()
                .items_start()
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(form::input(&row.name))
                        .when_some(errors.name, |el, e| el.child(form::message(e))),
                )
                // `flex-[2]`
                .child(
                    div()
                        .flex_1()
                        .map(|mut el| {
                            el.style().flex_grow = Some(2.);
                            el
                        })
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(form::input(&row.api_url))
                        .when_some(errors.api_url, |el, e| el.child(form::message(e))),
                )
                .child(
                    Button::new(("remove-ai-provider", i))
                        .variant(Variant::Ghost)
                        .size(Size::Icon)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            // `remove(index)`
                            if i < this.rows.len() {
                                this.rows.remove(i);
                            }
                            if i < this.errors.len() {
                                this.errors.remove(i);
                            }
                            cx.notify();
                        }))
                        .child(icon::trash_2().text_color(color::primary())),
                )
        });
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when(self.rows.is_empty(), |el| {
                el.child(
                    div()
                        .text_sm()
                        .text_color(color::muted_foreground())
                        .child("No custom providers defined. The built-in provider list will be used."),
                )
            })
            .children(rows)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(
                        Button::new("add-ai-provider")
                            .variant(Variant::Outline)
                            .on_click(cx.listener(|this, _, window, cx| {
                                // `append({ name: "", apiUrl: "" })`
                                this.rows.push(Self::row(None, window, cx));
                                cx.notify();
                            }))
                            .child(icon(Lucide::Plus))
                            .child("Add Provider"),
                    )
                    .child(
                        Button::new("save-ai-providers")
                            .loading(self.pending)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .child("Save"),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use dokploy_api::schema::ai::AiCustomProvider;

    use super::{RowErrors, validate};

    #[test]
    fn rows_like_zod() {
        let rows = [
            AiCustomProvider {
                name: "Internal".into(),
                api_url: "https://llm.internal/v1".into(),
            },
            AiCustomProvider {
                name: String::new(),
                api_url: "not a url".into(),
            },
        ];
        assert_eq!(
            validate(&rows),
            vec![
                RowErrors::default(),
                RowErrors {
                    name: Some("Name is required"),
                    api_url: Some("Please enter a valid URL"),
                },
            ]
        );
    }
}
