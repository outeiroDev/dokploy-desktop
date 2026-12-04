//! ≈ `ai/step-three.tsx`: revisión antes de crear.

use gpui_kit::component::input::Editor;
use gpui_kit::*;

use super::template_generator::TemplateGenerator;
use crate::globals::{color, radius};

fn heading(text: &'static str) -> Div {
    div().text_sm().font_weight(FontWeight::SEMIBOLD).child(text)
}

fn muted(text: impl Into<SharedString>) -> Div {
    div().text_sm().text_color(color::muted_foreground()).child(text.into())
}

/// `<li><strong>a</strong>:<span>b</span></li>`
fn item(name: String, value: String) -> Div {
    div()
        .flex()
        .gap_1()
        .child("•")
        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(format!("{name}:")))
        .child(div().ml_2().text_sm().text_color(color::muted_foreground()).child(value))
}

impl TemplateGenerator {
    pub(super) fn step_three(&self, cx: &mut Context<Self>) -> Div {
        let details = self.current_details(cx).unwrap_or_default();
        let server = self.server_name(cx).unwrap_or_else(|| "Dokploy Server".into());
        let compose = self.details.as_ref().map(|d| d.compose.clone());
        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Step 3: Review and Finalize"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(div().child(heading("Name")).child(muted(details.name.clone())))
                    .child(div().child(heading("Description")).child(muted(details.description.clone())))
                    .child(div().child(heading("Server")).child(muted(server)))
                    .child(
                        div().flex().flex_col().gap_2().child(heading("Docker Compose")).children(compose.map(|c| {
                            div()
                                .h(px(280.))
                                .rounded(radius::lg())
                                .border_1()
                                .border_color(color::input())
                                .overflow_hidden()
                                .font_family("monospace")
                                .child(Editor::new(&c).h_full().disabled(true))
                        })),
                    )
                    .child(
                        div().child(heading("Environment Variables")).child(
                            div().pl_5().children(
                                details.env_variables.iter().map(|e| item(e.name.clone(), e.value.clone())),
                            ),
                        ),
                    )
                    .child(
                        div().child(heading("Domains")).child(div().pl_5().children(details.domains.iter().map(|d| {
                            item(d.host.clone(), format!("{} - {}", d.port, d.service_name))
                        }))),
                    )
                    .child(
                        div().child(heading("Configuration Files")).child(
                            div().pl_5().children(
                                details
                                    .config_files
                                    .iter()
                                    .flatten()
                                    .map(|f| item(f.file_path.clone(), f.content.clone())),
                            ),
                        ),
                    ),
            )
    }
}
