//! ≈ `advanced/import/show-import.tsx` (compose): importar un template en base64,
//! previsualizándoo antes ("Template Information") con `compose.processTemplate`.

use std::rc::Rc;

use dokploy_api::routers::compose;
use dokploy_api::schema::compose_template::{ProcessedTemplate, TemplateMount};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Editor, EditorState, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::advanced::form::{self, error_message};
use crate::components::dashboard::application::advanced::{ServiceData, reload};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::card;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::api;

const IMPORT_WARNING: &str =
    "Warning: Importing a template will remove all existing environment variables, mounts, and domains from this service.";

pub struct ShowImport {
    service: Entity<ServiceData>,
    base64: Entity<TextareaState>,
    loading_template: bool,
    importing: bool,
}

impl ShowImport {
    pub fn new(service: Entity<ServiceData>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let base64 = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Enter your Base64 configuration here...")
                .rows(8)
        });
        Self {
            service,
            base64,
            loading_template: false,
            importing: false,
        }
    }

    fn base64(&self, cx: &mut App) -> Option<String> {
        let value = self.base64.read(cx).value().to_string();
        if value.is_empty() {
            sonner::error("Please enter a base64 template", cx);
            return None;
        }
        Some(value)
    }

    /// `handleLoadTemplate`
    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(base64) = self.base64(cx) else { return };
        self.loading_template = true;
        cx.notify();
        let id = self.service.read(cx).id.clone();
        let request = api::call(cx, move |c| async move { compose::process_template(&c, &id, &base64).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.loading_template = false;
                match result {
                    Ok(template) => open_template_info(cx.entity(), template, window, cx),
                    Err(_) => {
                        sonner::error("Error processing template", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `onSubmit`: `compose.import`.
    fn import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(base64) = self.base64(cx) else { return };
        self.importing = true;
        cx.notify();
        let id = self.service.read(cx).id.clone();
        let request = api::call(cx, move |c| async move { compose::import(&c, &id, &base64).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.importing = false;
                match result {
                    Ok(result) => {
                        sonner::success("Template imported successfully", None, cx);
                        // `warnSkippedDomains`
                        if !result.skipped_domains.is_empty() {
                            sonner::error("Some template domains were not created", cx);
                        }
                        this.base64.update(cx, |s, cx| s.set_value("", window, cx));
                        reload(&this.service, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        sonner::error(format!("Error importing template: {}", error_message(&err)), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ShowImport {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        form::card()
            .child(card::card_header().child(form::header_text("Import", "Import your Template configuration")))
            .child(
                card::card_content()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(alert_block(AlertType::Warning, IMPORT_WARNING))
                    .child(form::item(
                        Some(form::label("Configuration (Base64)").into_any_element()),
                        Textarea::new(&self.base64).min_h(px(200.)).font_family("monospace"),
                        None,
                        None,
                    ))
                    .child(
                        div().flex().justify_end().gap_2().child(
                            Button::new("load-template")
                                .variant(Variant::Outline)
                                .loading(self.loading_template)
                                .on_click(cx.listener(|this, _, window, cx| this.load(window, cx)))
                                .child("Load"),
                        ),
                    ),
            )
    }
}

/// Diálogo "Template Information".
struct TemplateInfo {
    parent: Entity<ShowImport>,
    template: ProcessedTemplate,
    compose: Entity<EditorState>,
    _observe: Subscription,
}

fn open_template_info(parent: Entity<ShowImport>, template: ProcessedTemplate, window: &mut Window, cx: &mut App) {
    let compose = cx.new(|cx| {
        let mut state = EditorState::new(window, cx).language("yaml").line_number(true);
        state.set_value(template.compose.clone(), window, cx);
        state.set_readonly(true, cx);
        state
    });
    let view = cx.new(|cx| TemplateInfo {
        // "Import" mostra o `isPending` do pai.
        _observe: cx.observe(&parent, |_, _, cx| cx.notify()),
        parent,
        template,
        compose,
    });
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w(px(768.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_2xl().font_weight(FontWeight::BOLD).child("Template Information"))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child("Review the template information before importing")
                            .child(alert_block(
                                AlertType::Warning,
                                "Warning: This will remove all existing environment variables, mounts, and domains from this service.",
                            )),
                    ),
            )
            .child(
                div()
                    .id("template-info-scroll")
                    .max_h(window.viewport_size().height * 0.6)
                    .overflow_y_scroll()
                    .pr_1()
                    .child(view.clone()),
            )
    });
}

/// Encabezado de sección: icona `text-primary` + `h3 text-lg font-semibold`.
fn section_title(glyph: Lucide, title: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(icon(glyph).size_5().text_color(color::primary()))
        .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(title))
}

/// `rounded-lg border bg-card p-2 font-mono text-sm`
fn mono_box() -> Div {
    div()
        .rounded(radius::lg())
        .border_1()
        .border_color(color::border())
        .bg(color::card())
        .p_2()
        .font_family("monospace")
        .text_sm()
}

impl Render for TemplateInfo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.template.template;
        let importing = self.parent.read(cx).importing;
        let compose_height = (self.template.compose.lines().count() as f32 * 20. + 16.)
            .min(f32::from(window.viewport_size().height) * 0.45);
        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(section_title(Lucide::CodeXml, "Docker Compose"))
                    .child(
                        div()
                            .h(px(compose_height.max(120.)))
                            .rounded(radius::md())
                            .border_1()
                            .border_color(color::border())
                            .font_family("monospace")
                            .child(Editor::new(&self.compose).h_full()),
                    ),
            )
            .child(div().h_px().w_full().bg(color::border()))
            .when(!t.domains.is_empty(), |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(section_title(Lucide::Earth, "Domains"))
                        .child(div().flex().flex_col().gap_3().children(t.domains.iter().map(|d| {
                            div()
                                .rounded(radius::lg())
                                .border_1()
                                .border_color(color::border())
                                .bg(color::card())
                                .p_3()
                                .shadow_xs()
                                .child(div().font_weight(FontWeight::MEDIUM).child(d.service_name.clone()))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .text_sm()
                                        .text_color(color::muted_foreground())
                                        .child(format!("Port: {}", d.port_label()))
                                        .when_some(d.host.clone().filter(|h| !h.is_empty()), |el, h| {
                                            el.child(format!("Host: {h}"))
                                        })
                                        .when_some(d.path.clone().filter(|p| !p.is_empty()), |el, p| {
                                            el.child(format!("Path: {p}"))
                                        }),
                                )
                        }))),
                )
            })
            .when(!t.envs.is_empty(), |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(section_title(Lucide::CodeXml, "Environment Variables"))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .children(t.envs.iter().map(|env| mono_box().truncate().child(env.clone()))),
                        ),
                )
            })
            .when(!t.mounts.is_empty(), |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(section_title(Lucide::HardDrive, "Mounts"))
                        .child(div().flex().flex_col().gap_2().children(t.mounts.iter().enumerate().map(
                            |(ix, mount)| {
                                let path = mount.file_path.clone();
                                let mount = Rc::new(mount.clone());
                                mono_box()
                                    .id(("template-mount", ix))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(color::secondary()))
                                    .on_click(move |_, window, cx| open_mount_content(&mount, window, cx))
                                    .child(path)
                            },
                        ))),
                )
            })
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .pt_4()
                    .child(
                        Button::new("template-cancel")
                            .variant(Variant::Outline)
                            .on_click(|_, window, cx| window.close_dialog(cx))
                            .child("Cancel"),
                    )
                    .child(
                        Button::new("template-import")
                            .loading(importing)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.parent.update(cx, |p, cx| p.import(window, cx));
                                cx.notify();
                            }))
                            .child("Import"),
                    ),
            )
    }
}

/// Diálogo co contido dun mount do template.
fn open_mount_content(mount: &TemplateMount, window: &mut Window, cx: &mut App) {
    let editor = cx.new(|cx| {
        let mut state = EditorState::new(window, cx).language("yaml").line_number(true);
        state.set_value(mount.content.clone(), window, cx);
        state.set_readonly(true, cx);
        state
    });
    let title = mount.file_path.clone();
    window.open_dialog(cx, move |dialog, window, _| {
        let height = window.viewport_size().height * 0.45;
        dialog
            .w(window.viewport_size().width * 0.5)
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_xl().font_weight(FontWeight::BOLD).child(title.clone()))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child("Mount File Content"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(div().h(height).pr_4().font_family("monospace").child(Editor::new(&editor).h_full()))
                    .child(
                        div().flex().justify_end().gap_2().pt_4().child(
                            Button::new("mount-content-close")
                                .on_click(|_, window, cx| window.close_dialog(cx))
                                .child("Close"),
                        ),
                    ),
            )
    });
}
