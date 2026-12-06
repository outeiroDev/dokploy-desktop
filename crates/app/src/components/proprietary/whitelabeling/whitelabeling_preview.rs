//! ≈ `components/proprietary/whitelabeling/whitelabeling-preview.tsx` (`WhitelabelingPreview`):
//! cabeceira de sidebar, contido e pé simulados co nome, o logo e o texto do pé.
//!
//! A app só ten tema escuro (`resolvedTheme !== "light"`), así que o logo é sempre `logoUrl`.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::card;
use crate::globals::{color, radius};
use crate::utils::{api, session};

/// `config` (os campos que usa a vista previa).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PreviewConfig {
    pub app_name: String,
    pub logo_url: String,
    pub logo_light_url: String,
    pub dual_mode_branding: bool,
    pub footer_text: String,
}

impl PreviewConfig {
    /// `config.appName || "Dokploy"`
    pub fn app_name(&self) -> &str {
        if self.app_name.is_empty() { "Dokploy" } else { &self.app_name }
    }

    /// `effectiveLogoUrl` co tema escuro.
    pub fn effective_logo_url(&self) -> &str {
        &self.logo_url
    }

    /// `appName.charAt(0).toUpperCase()`
    pub fn initial(&self) -> String {
        self.app_name().chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default()
    }
}

pub struct WhitelabelingPreview {
    config: PreviewConfig,
    /// O `<img src>`: a URL e a imaxe xa descargada (se se puido).
    logo: Option<(String, Option<Arc<Image>>)>,
    _load: Option<Task<()>>,
}

impl WhitelabelingPreview {
    pub fn new() -> Self {
        Self {
            config: PreviewConfig::default(),
            logo: None,
            _load: None,
        }
    }

    /// `config={form.watch()}`: só repinta se cambiou algo.
    pub fn set_config(&mut self, config: PreviewConfig, cx: &mut Context<Self>) {
        if config == self.config {
            return;
        }
        let url = config.effective_logo_url().to_string();
        self.config = config;
        if self.logo.as_ref().map(|(u, _)| u.as_str()) != Some(url.as_str()) {
            self.load_logo(url, cx);
        }
        cx.notify();
    }

    /// Descarga o logo (con 400 ms de espera mentres se escribe a URL).
    fn load_logo(&mut self, url: String, cx: &mut Context<Self>) {
        self.logo = Some((url.clone(), None));
        if url.is_empty() {
            self._load = None;
            return;
        }
        self._load = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(400)).await;
            let Ok(request) = this.update(cx, |_, cx| {
                let url = url.clone();
                api::call(cx, move |c| async move { c.fetch_bytes(&url).await })
            }) else {
                return;
            };
            let image = request.await.ok().and_then(session::image_from_bytes);
            this.update(cx, |this, cx| {
                if let Some((u, img)) = this.logo.as_mut()
                    && *u == url
                {
                    *img = image;
                    cx.notify();
                }
            })
            .ok();
        }));
    }
}

impl Render for WhitelabelingPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let config = &self.config;
        let loaded = self.logo.as_ref().and_then(|(_, image)| image.clone());
        let logo = match loaded {
            Some(image) => img(image).size_8().rounded(radius::sm()).object_fit(ObjectFit::Contain).into_any_element(),
            // Sen logo (ou mentres carga): a inicial sobre `bg-primary`.
            None => div()
                .size_8()
                .rounded(radius::sm())
                .flex()
                .items_center()
                .justify_center()
                .bg(color::primary())
                .text_color(color::primary_foreground())
                .font_weight(FontWeight::BOLD)
                .text_sm()
                .child(config.initial())
                .into_any_element(),
        };
        // `Card className="bg-transparent"`
        div()
            .flex()
            .flex_col()
            .rounded(radius::xl())
            .border_1()
            .border_color(color::alpha(color::foreground(), 0.1))
            .text_sm()
            .child(
                card::card_header()
                    .child(card::card_title("Live Preview"))
                    .child(card::description("A quick preview of how your branding changes will look.")),
            )
            .child(
                card::card_content().child(
                    div()
                        .rounded(radius::lg())
                        .border_1()
                        .border_color(color::border())
                        .overflow_hidden()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .p_4()
                                .border_b_1()
                                .border_color(color::border())
                                .bg(color::sidebar())
                                .child(logo)
                                .child(div().font_weight(FontWeight::SEMIBOLD).text_sm().child(config.app_name().to_string())),
                        )
                        .child(
                            div()
                                .p_4()
                                .bg(color::background())
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .mb_3()
                                        .child(div().h_2().w_16().rounded_full().bg(color::primary()))
                                        .child(div().h_2().w_24().rounded_full().bg(color::muted())),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .gap_2()
                                        .child(
                                            div()
                                                .px_3()
                                                .py_1p5()
                                                .rounded(radius::md())
                                                .text_xs()
                                                .bg(color::primary())
                                                .text_color(color::primary_foreground())
                                                .font_weight(FontWeight::MEDIUM)
                                                .child("Button"),
                                        )
                                        .child(
                                            div()
                                                .px_3()
                                                .py_1p5()
                                                .rounded(radius::md())
                                                .text_xs()
                                                .border_1()
                                                .border_color(color::border())
                                                .font_weight(FontWeight::MEDIUM)
                                                .child("Secondary"),
                                        ),
                                ),
                        )
                        .when(!config.footer_text.is_empty(), |el| {
                            el.child(
                                div()
                                    .px_4()
                                    .py_2()
                                    .border_t_1()
                                    .border_color(color::border())
                                    .text_xs()
                                    .text_color(color::muted_foreground())
                                    .text_center()
                                    .bg(color::sidebar())
                                    .child(config.footer_text.clone()),
                            )
                        }),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::PreviewConfig;

    #[test]
    fn name_and_initial() {
        let mut c = PreviewConfig::default();
        assert_eq!(c.app_name(), "Dokploy");
        assert_eq!(c.initial(), "D");
        c.app_name = "acme".into();
        assert_eq!(c.initial(), "A");
    }
}
