//! ≈ `components/dashboard/project/add-import.tsx`: "Import Compose" dende un export
//! en base64, con vista previa (compose, dominios, variables, mounts) antes de importar.

use dokploy_api::routers::compose::{self, CreateCompose, PreviewTemplate, TemplateInfo, TemplateMount};
use dokploy_api::schema::ServerOption;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Editor, EditorState, Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::form::{self, FormSelect, HasServerChoice, ServerChoice};
use crate::components::dashboard::projects::handle_project::OnSaved;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::{api, session};

pub struct AddImport {
    environment_id: String,
    slug: String,
    name: Entity<InputState>,
    app_name: Entity<InputState>,
    base64: Entity<TextareaState>,
    server: Entity<FormSelect>,
    has_servers: bool,
    errors: Vec<(&'static str, SharedString)>,
    loading: bool,
    on_created: OnSaved,
    _subs: Vec<Subscription>,
}

pub fn open(environment_id: String, project_name: String, on_created: OnSaved, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| AddImport::new(environment_id, &project_name, on_created, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(576.))
            .title(form::dialog_title(
                "Import Compose",
                Some("Paste a base64-encoded compose export to preview and import it"),
            ))
            .child(view.clone())
    });
}

impl HasServerChoice for AddImport {
    fn set_servers(&mut self, servers: Vec<ServerOption>, _show_local: bool, cx: &mut Context<Self>) {
        self.has_servers = !servers.is_empty();
        cx.notify();
    }
}

impl AddImport {
    fn new(environment_id: String, project_name: &str, on_created: OnSaved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let slug = form::slugify(project_name);
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("My App"));
        let app_name = cx.new(|cx| InputState::new(window, cx).placeholder("my-app").default_value(format!("{slug}-")));
        let base64 = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Paste your base64-encoded compose export here...")
                .rows(6)
        });
        let server = ServerChoice::load(true, window, cx);
        let subs = vec![cx.subscribe_in(&name, window, |this: &mut Self, input, e: &InputEvent, window, cx| {
            if matches!(e, InputEvent::Change) {
                let value = format!("{}-{}", this.slug, form::slugify(&input.read(cx).value()));
                this.app_name.update(cx, |s, cx| s.set_value(value, window, cx));
            }
        })];
        Self {
            environment_id,
            slug,
            name,
            app_name,
            base64,
            server,
            has_servers: false,
            errors: Vec::new(),
            loading: false,
            on_created,
            _subs: subs,
        }
    }

    fn error_for(&self, key: &str) -> Option<SharedString> {
        self.errors.iter().find(|(k, _)| *k == key).map(|(_, e)| e.clone())
    }

    /// `handleLoad`: `compose.previewTemplate` e abre a vista previa.
    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.loading {
            return;
        }
        let name = self.name.read(cx).value().to_string();
        let app_name = self.app_name.read(cx).value().to_string();
        let base64 = self.base64.read(cx).value().trim().to_string();
        self.errors.clear();
        if name.is_empty() {
            self.errors.push(("name", "Name is required".into()));
        }
        if let Err(e) = form::validate_app_name(&app_name) {
            self.errors.push(("appName", e.into()));
        }
        if base64.is_empty() {
            self.errors.push(("base64", "Base64 content is required".into()));
        }
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }
        let server_id = form::server_id(&self.server, cx);
        let input = PreviewTemplate {
            app_name: app_name.clone(),
            base64: base64.clone(),
            server_id: server_id.clone(),
        };
        self.loading = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { compose::preview_template(&c, &input).await });
        let pending = ImportRequest {
            environment_id: self.environment_id.clone(),
            name,
            app_name,
            base64,
            server_id,
            on_created: self.on_created.clone(),
        };
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.loading = false;
                match result {
                    Ok(info) => open_preview(info, pending, window, cx),
                    Err(err) => {
                        sonner::error(form::error_message(&err), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for AddImport {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_cloud = session::session(cx).read(cx).is_cloud;
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(form::field(form::label("Name"), Input::new(&self.name).h_10(), self.error_for("name")))
            .when(self.has_servers, |el| {
                el.child(form::field(
                    form::label_with_help(
                        "import-server-help",
                        format!("Select a Server {}", if is_cloud { "" } else { "(Optional)" }),
                        "If no server is selected, the compose will be deployed on the server where the user is logged in.",
                    ),
                    self.server.clone(),
                    None,
                ))
            })
            .child(form::field(form::label("App Name"), Input::new(&self.app_name).h_10(), self.error_for("appName")))
            .child(form::field(
                form::label("Configuration (Base64)"),
                Textarea::new(&self.base64).h_32().font_family("monospace"),
                self.error_for("base64"),
            ))
            .child(
                div().flex().justify_end().child(
                    Button::new("load-import")
                        .variant(Variant::Outline)
                        .loading(self.loading)
                        .on_click(cx.listener(|this, _, window, cx| this.load(window, cx)))
                        .child("Load"),
                ),
            )
    }
}

/// Datos para `handleImport` (`compose.create` + `compose.import`).
#[derive(Clone)]
struct ImportRequest {
    environment_id: String,
    name: String,
    app_name: String,
    base64: String,
    server_id: Option<String>,
    on_created: OnSaved,
}

/// Editor de só lectura co contido dado (`CodeEditor readOnly`).
fn code_view(value: String, language: &'static str, window: &mut Window, cx: &mut App) -> Entity<EditorState> {
    cx.new(|cx| {
        let mut state = EditorState::new(window, cx).language(language);
        state.set_value(value, window, cx);
        state
    })
}

fn section_title(glyph: Lucide, title: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(icon(glyph).size_5().text_color(color::primary()))
        .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(title))
}

/// `rounded-lg border bg-card p-2`
fn tile() -> Div {
    div()
        .rounded(radius::lg())
        .border_1()
        .border_color(color::border())
        .bg(color::card())
        .p_2()
}

/// "Template Information": vista previa antes de importar (`max-w-[60vw]`).
fn open_preview(info: TemplateInfo, request: ImportRequest, window: &mut Window, cx: &mut App) {
    let compose = code_view(info.compose.clone(), "yaml", window, cx);
    let importing = cx.new(|_| false);
    let width = window.viewport_size().width * 0.6;
    window.open_dialog(cx, move |dialog, window, cx| {
        let is_importing = *importing.read(cx);
        let (request, importing) = (request.clone(), importing.clone());
        let t = &info.template;
        dialog
            .w(width)
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_2xl().font_weight(FontWeight::BOLD).child("Template Information"))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child("Review the template information before importing"),
                    )
                    .child(alert_block(
                        AlertType::Warning,
                        "Warning: This will remove all existing environment variables, mounts, and domains from this service.",
                    )),
            )
            .child(
                div()
                    .id("import-preview-scroll")
                    .max_h(window.viewport_size().height * 0.65)
                    .overflow_y_scroll()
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
                                    .h(px(320.))
                                    .rounded(radius::lg())
                                    .border_1()
                                    .border_color(color::input())
                                    .overflow_hidden()
                                    .font_family("monospace")
                                    .child(Editor::new(&compose).h_full().disabled(true)),
                            ),
                    )
                    .when(!t.domains.is_empty(), |el| {
                        el.child(div().h_px().bg(color::border())).child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_4()
                                .child(section_title(Lucide::Earth, "Domains"))
                                .children(t.domains.iter().map(|d| {
                                    let port = match &d.port {
                                        serde_json::Value::String(s) => s.clone(),
                                        other => other.to_string(),
                                    };
                                    tile()
                                        .p_3()
                                        .child(div().font_weight(FontWeight::MEDIUM).child(d.service_name.clone()))
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(color::muted_foreground())
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(format!("Port: {port}"))
                                                .when_some(d.host.clone(), |el, h| el.child(format!("Host: {h}")))
                                                .when_some(d.path.clone(), |el, p| el.child(format!("Path: {p}"))),
                                        )
                                })),
                        )
                    })
                    .when(!t.envs.is_empty(), |el| {
                        el.child(div().h_px().bg(color::border())).child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_4()
                                .child(section_title(Lucide::CodeXml, "Environment Variables"))
                                .child(div().flex().flex_col().gap_2().children(t.envs.iter().map(|e| {
                                    tile().truncate().font_family("monospace").text_sm().child(e.clone())
                                }))),
                        )
                    })
                    .when(!t.mounts.is_empty(), |el| {
                        el.child(div().h_px().bg(color::border())).child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_4()
                                .child(section_title(Lucide::HardDrive, "Mounts"))
                                .child(div().flex().flex_col().gap_2().children(t.mounts.iter().enumerate().map(
                                    |(i, m)| {
                                        let mount = m.clone();
                                        tile()
                                            .id(("mount", i))
                                            .font_family("monospace")
                                            .text_sm()
                                            .cursor_pointer()
                                            .hover(|s| s.bg(color::secondary()))
                                            .on_click(move |_, window, cx| open_mount(mount.clone(), window, cx))
                                            .child(m.file_path.clone())
                                    },
                                ))),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .pt_4()
                    .child(
                        Button::new("cancel-import")
                            .variant(Variant::Outline)
                            .on_click(|_, window, cx| window.close_dialog(cx))
                            .child("Cancel"),
                    )
                    .child(
                        Button::new("confirm-import")
                            .loading(is_importing)
                            .on_click(move |_, window, cx| {
                                importing.update(cx, |v, cx| {
                                    *v = true;
                                    cx.notify();
                                });
                                import(request.clone(), importing.clone(), window, cx);
                            })
                            .child("Import"),
                    ),
            )
    });
}

/// "Mount File Content" (`max-w-[50vw]`).
fn open_mount(mount: TemplateMount, window: &mut Window, cx: &mut App) {
    let editor = code_view(mount.content.clone(), "yaml", window, cx);
    let width = window.viewport_size().width * 0.5;
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w(width)
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_xl().font_weight(FontWeight::BOLD).child(mount.file_path.clone()))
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
                    .h(window.viewport_size().height * 0.45)
                    .rounded(radius::lg())
                    .border_1()
                    .border_color(color::input())
                    .overflow_hidden()
                    .font_family("monospace")
                    .child(Editor::new(&editor).h_full().disabled(true)),
            )
            .child(
                div().flex().justify_end().pt_4().child(
                    Button::new("close-mount")
                        .on_click(|_, window, cx| window.close_dialog(cx))
                        .child("Close"),
                ),
            )
    });
}

/// `handleImport`: crea o compose, importa a configuración e pecha os diálogos.
fn import(request: ImportRequest, importing: Entity<bool>, window: &mut Window, cx: &mut App) {
    let on_created = request.on_created.clone();
    let call = api::call(cx, move |c| async move {
        let created = compose::create(
            &c,
            &CreateCompose {
                name: request.name,
                description: None,
                environment_id: request.environment_id,
                compose_type: "docker-compose".into(),
                app_name: request.app_name,
                server_id: request.server_id,
            },
        )
        .await?;
        compose::import_template(&c, &created.compose_id, &request.base64).await
    });
    window
        .spawn(cx, async move |cx| {
            let result = call.await;
            cx.update(|window, cx| {
                importing.update(cx, |v, cx| {
                    *v = false;
                    cx.notify();
                });
                match result {
                    Ok(skipped) => {
                        sonner::success("Compose imported successfully", None, cx);
                        // `warnSkippedDomains`
                        if !skipped.is_empty() {
                            sonner::error("Some template domains were not created", cx);
                        }
                        // Pecha a vista previa e o formulario.
                        window.close_dialog(cx);
                        window.close_dialog(cx);
                        on_created(window, cx);
                    }
                    Err(err) => {
                        sonner::error(form::error_message(&err), cx);
                    }
                }
            })
            .ok();
        })
        .detach();
}
