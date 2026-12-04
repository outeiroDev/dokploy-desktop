//! ≈ `ai/step-two.tsx`: suxestións da IA e edición da variante escollida
//! (descrición, compose, variables, dominios e ficheiros de configuración).

use dokploy_api::routers::ai::{EnvVariable, SuggestionDomain};
use gpui_kit::component::input::{Editor, EditorState, Input};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::template_generator::{SuggestState, TemplateGenerator};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon, trash_2};
use crate::globals::{color, radius};

fn bot_header(title: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_4()
        .child(icon(Lucide::Bot).size_16().text_color(color::primary()))
        .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).child(title))
}

fn code_box(editor: &Entity<EditorState>, height: Pixels) -> Div {
    div()
        .h(height)
        .rounded(radius::lg())
        .border_1()
        .border_color(color::input())
        .overflow_hidden()
        .font_family("monospace")
        .child(Editor::new(editor).h_full())
}

/// `ScrollArea className="rounded-md border"` cos contidos do acordeón.
fn bordered() -> Div {
    div()
        .w_full()
        .rounded(radius::md())
        .border_1()
        .border_color(color::border())
}

impl TemplateGenerator {
    pub(super) fn step_two(&self, _: &mut Window, cx: &mut Context<Self>) -> Div {
        match &self.suggest_state {
            SuggestState::Failed(message) => {
                return div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_4()
                    .child(bot_header("Error"))
                    .child(alert_block(AlertType::Error, message.clone()));
            }
            SuggestState::Pending => {
                return div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_4()
                    .child(bot_header("AI is processing your request"))
                    .child(
                        div()
                            .text_color(color::muted_foreground())
                            .child("Generating template suggestions based on your input..."),
                    )
                    .child(div().child(self.user_input.read(cx).value().to_string()));
            }
            SuggestState::Idle => {}
        }

        let body = match &self.details {
            None => {
                let options = self.suggestions.iter().enumerate().map(|(i, s)| {
                    let suggestion = s.clone();
                    div()
                        .id(("ai-suggestion", i))
                        .flex()
                        .items_start()
                        .gap_3()
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.select_variant(suggestion.clone(), window, cx)
                        }))
                        .child(
                            div()
                                .mt_1()
                                .size_4()
                                .flex_shrink_0()
                                .rounded_full()
                                .border_1()
                                .border_color(color::primary()),
                        )
                        .child(
                            div()
                                .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(s.name.clone()))
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(color::muted_foreground())
                                        .child(s.short_description.clone()),
                                ),
                        )
                });
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child("Based on your input, we suggest the following variants:")
                    .child(div().flex().flex_col().gap_4().children(options))
            }
            Some(v) => {
                let section = |id: &'static str, title: &'static str, content: AnyElement, cx: &mut Context<Self>| {
                    let open = self.open_section == Some(id);
                    div()
                        .flex()
                        .flex_col()
                        .border_b_1()
                        .border_color(color::border())
                        .child(
                            div()
                                .id(id)
                                .flex()
                                .items_center()
                                .justify_between()
                                .py_4()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .cursor_pointer()
                                .hover(|s| s.underline())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_section = if this.open_section == Some(id) { None } else { Some(id) };
                                    cx.notify();
                                }))
                                .child(title)
                                .child(
                                    icon(Lucide::ChevronDown)
                                        .text_color(color::muted_foreground())
                                        .when(open, |i| i.rotate(percentage(0.5))),
                                ),
                        )
                        .when(open, |el| el.child(div().pb_4().child(content)))
                };

                let envs = v.envs.iter().enumerate().map(|(i, row)| {
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().child(Input::new(&row.name).h_10()))
                        .child(div().w(px(220.)).child(Input::new(&row.value).h_10().mask_toggle()))
                        .child(
                            Button::new(("remove-env", i))
                                .variant(Variant::Ghost)
                                .size(Size::Icon)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(d) = &mut this.details {
                                        d.envs.remove(i);
                                    }
                                    cx.notify();
                                }))
                                .child(trash_2()),
                        )
                });
                let env_section = bordered()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .children(envs)
                    .child(
                        div().child(
                            Button::new("add-env")
                                .variant(Variant::Outline)
                                .size(Size::Sm)
                                .mt_2()
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let row = this.env_row(&EnvVariable::default(), window, cx);
                                    if let Some(d) = &mut this.details {
                                        d.envs.push(row);
                                    }
                                    cx.notify();
                                }))
                                .child(div().mr_2().child(icon(Lucide::CirclePlus)))
                                .child("Add Variable"),
                        ),
                    );

                let domains = v.domains.iter().enumerate().map(|(i, row)| {
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().child(Input::new(&row.host).h_10()))
                        .child(div().w_24().child(Input::new(&row.port).h_10()))
                        .child(div().flex_1().child(Input::new(&row.service).h_10()))
                        .child(
                            Button::new(("remove-domain", i))
                                .variant(Variant::Ghost)
                                .size(Size::Icon)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(d) = &mut this.details {
                                        d.domains.remove(i);
                                    }
                                    cx.notify();
                                }))
                                .child(trash_2()),
                        )
                });
                let domain_section = bordered()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .children(domains)
                    .child(
                        div().child(
                            Button::new("add-domain")
                                .variant(Variant::Outline)
                                .size(Size::Sm)
                                .mt_2()
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let row = this.domain_row(
                                        &SuggestionDomain {
                                            host: String::new(),
                                            port: 80,
                                            service_name: String::new(),
                                        },
                                        window,
                                        cx,
                                    );
                                    if let Some(d) = &mut this.details {
                                        d.domains.push(row);
                                    }
                                    cx.notify();
                                }))
                                .child(div().mr_2().child(icon(Lucide::CirclePlus)))
                                .child("Add Domain"),
                        ),
                    );

                let config_section = bordered().p_4().flex().flex_col().gap_4().map(|el| {
                    if v.config_files.is_empty() {
                        el.child(
                            div()
                                .py_8()
                                .text_center()
                                .text_color(color::muted_foreground())
                                .child("This template doesn't require any configuration files.")
                                .child(
                                    div()
                                        .text_sm()
                                        .mt_2()
                                        .child("All necessary configurations are handled through environment variables."),
                                ),
                        )
                    } else {
                        el.child(
                            div()
                                .text_sm()
                                .text_color(color::muted_foreground())
                                .mb_4()
                                .child("This template requires the following configuration files to be mounted:"),
                        )
                        .children(v.config_files.iter().map(|(path, editor)| {
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .p_4()
                                .border_1()
                                .border_color(color::border())
                                .rounded(radius::lg())
                                .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(color::primary()).child(path.clone()))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(color::muted_foreground())
                                        .child(format!("Will be mounted as: ../files{path}")),
                                )
                                .child(code_box(editor, px(200.)))
                        }))
                    }
                });

                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .mb_6()
                            .child(div().text_xl().font_weight(FontWeight::BOLD).child(v.base.name.clone()))
                            .child(
                                div()
                                    .mt_2()
                                    .text_color(color::muted_foreground())
                                    .child(v.base.short_description.clone()),
                            ),
                    )
                    .child(section(
                        "description",
                        "Description",
                        bordered()
                            .p_4()
                            .text_sm()
                            .text_color(color::muted_foreground())
                            .child(v.base.description.clone())
                            .into_any_element(),
                        cx,
                    ))
                    .child(section("docker-compose", "Docker Compose", code_box(&v.compose, px(320.)).into_any_element(), cx))
                    .child(section("env-variables", "Environment Variables", env_section.into_any_element(), cx))
                    .child(section("domains", "Domains", domain_section.into_any_element(), cx))
                    .child(section("mounts", "Configuration Files", config_section.into_any_element(), cx))
            }
        };

        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_6()
                    .pb_8()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Step 2: Choose a Variant"))
                    .child(body),
            )
            .when(self.details.is_some(), |el| {
                el.child(
                    div().flex().justify_between().child(
                        Button::new("change-variant")
                            .variant(Variant::Outline)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.details = None;
                                cx.notify();
                            }))
                            .child("Change Variant"),
                    ),
                )
            })
    }
}
