//! ≈ `export-import/import-project.tsx`: "Import project" dende un ficheiro `.dokploy`
//! (vista previa e servidor destino antes de importar).

use std::path::PathBuf;
use std::rc::Rc;

use dokploy_api::routers::project_export_import::{self, BundlePreview, ImportInput, PreviewInput};
use dokploy_api::routers::server;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::passphrase_fields::{MIN_PASSPHRASE_LENGTH, passphrase_field, passphrase_input};
use crate::components::dashboard::project::form::{self, FormSelect, FormSelectEvent, SelectOption};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::{api, session};

const LOCAL_SERVER: &str = "local";

pub type OnImported = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct ImportProject {
    file: Option<PathBuf>,
    bundle: Option<String>,
    passphrase: Entity<InputState>,
    preview: Option<BundlePreview>,
    server: Entity<FormSelect>,
    previewing: bool,
    importing: bool,
    on_imported: OnImported,
    _subs: Vec<Subscription>,
}

/// Botón "Import project" da cabeceira de Projects.
pub fn button(on_imported: OnImported) -> Button {
    Button::new("import-project")
        .variant(Variant::Outline)
        .on_click(move |_, window, cx| open(on_imported.clone(), window, cx))
        .child(div().mr_2().child(icon(Lucide::Upload)))
        .child("Import project")
}

pub fn open(on_imported: OnImported, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| ImportProject::new(on_imported, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w(px(672.))
            .title(form::dialog_title(
                "Import project",
                Some(
                    "Create a new project from a file exported from another Dokploy instance. Services are created but not deployed.",
                ),
            ))
            .child(
                div()
                    .id("import-project-scroll")
                    .max_h(window.viewport_size().height * 0.7)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}

impl ImportProject {
    fn new(on_imported: OnImported, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let passphrase = cx.new(|cx| InputState::new(window, cx).masked(true));
        let is_cloud = session::session(cx).read(cx).is_cloud;
        let server = cx.new(|_| {
            let mut options = Vec::new();
            if !is_cloud {
                options.push(SelectOption::new(LOCAL_SERVER, "Dokploy server"));
            }
            FormSelect::new("Select the server for the services")
                .with_options(options, if is_cloud { "" } else { LOCAL_SERVER })
        });
        let subs = vec![
            cx.subscribe(&passphrase, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.subscribe(&server, |_, _, _: &FormSelectEvent, cx| cx.notify()),
        ];
        // `server.withSSHKey`
        let request = api::call(cx, |c| async move { server::with_ssh_key_options(&c).await });
        let target = server.clone();
        cx.spawn(async move |_, cx| {
            if let Ok(servers) = request.await {
                target
                    .update(cx, |s, cx| {
                        let mut options = Vec::new();
                        if !is_cloud {
                            options.push(SelectOption::new(LOCAL_SERVER, "Dokploy server"));
                        }
                        options.extend(servers.into_iter().map(|s| SelectOption::new(s.server_id, s.name)));
                        s.set_options(options, cx);
                    });
            }
        })
        .detach();
        Self {
            file: None,
            bundle: None,
            passphrase,
            preview: None,
            server,
            previewing: false,
            importing: false,
            on_imported,
            _subs: subs,
        }
    }

    /// `<Input type="file" accept=".dokploy">`
    fn pick_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Export file".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let bundle = std::fs::read_to_string(&path).ok();
            this.update(cx, |this, cx| {
                this.preview = None;
                this.bundle = bundle;
                this.file = Some(path);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn continue_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bundle) = self.bundle.clone() else { return };
        let input = PreviewInput {
            bundle,
            passphrase: self.passphrase.read(cx).value().to_string(),
        };
        self.previewing = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { project_export_import::import_preview(&c, &input).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.previewing = false;
                match result {
                    Ok(preview) => this.preview = Some(preview),
                    Err(err) => {
                        let message = form::error_message(&err);
                        sonner::error(if message.is_empty() { "Invalid bundle".into() } else { message }, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bundle) = self.bundle.clone() else { return };
        let server = self.server.read(cx).value().to_string();
        let input = ImportInput {
            bundle,
            passphrase: self.passphrase.read(cx).value().to_string(),
            server_id: (server != LOCAL_SERVER).then_some(server),
        };
        self.importing = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { project_export_import::import(&c, &input).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.importing = false;
                match result {
                    Ok(result) => {
                        (this.on_imported)(window, cx);
                        sonner::success(format!("Imported as \"{}\"", result.project_name), None, cx);
                        window.close_dialog(cx);
                        // `toast.warning`
                        for warning in result.warnings {
                            sonner::error(warning, cx);
                        }
                    }
                    Err(err) => {
                        let message = form::error_message(&err);
                        sonner::error(if message.is_empty() { "Import failed".into() } else { message }, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ImportProject {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match &self.preview {
            None => {
                let file_name = self
                    .file
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().to_string());
                // `<Input type="file">`: `h-10 rounded-lg border border-input bg-input/30`
                let file_input = div()
                    .id("bundle-file")
                    .flex()
                    .items_center()
                    .gap_2()
                    .h_10()
                    .px_3()
                    .rounded(radius::lg())
                    .border_1()
                    .border_color(color::input())
                    .bg(color::alpha(color::input(), 0.3))
                    .text_sm()
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, window, cx| this.pick_file(window, cx)))
                    .child(div().font_weight(FontWeight::MEDIUM).child("Choose File"))
                    .child(
                        div()
                            .text_color(color::muted_foreground())
                            .truncate()
                            .child(file_name.unwrap_or_else(|| "No file chosen".into())),
                    );
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(form::field(form::label("Export file"), file_input, None))
                    .child(passphrase_field("Passphrase", None, passphrase_input(&self.passphrase, false), None))
            }
            Some(preview) => div()
                .flex()
                .flex_col()
                .gap_4()
                .child(form::field(form::label("Server"), self.server.clone(), None))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .p_3()
                        .rounded(radius::md())
                        .border_1()
                        .border_color(color::border())
                        .text_sm()
                        .children(preview.environments.iter().map(|env| {
                            div()
                                .child(div().font_weight(FontWeight::MEDIUM).child(env.name.clone()))
                                .child(
                                    div().ml_4().text_color(color::muted_foreground()).children(
                                        env.services
                                            .iter()
                                            .map(|s| div().child(format!("• {} ({})", s.name, s.kind))),
                                    ),
                                )
                        })),
                )
                .when(!preview.warnings.is_empty(), |el| {
                    el.child(alert_block(
                        AlertType::Warning,
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .pl_4()
                            .children(preview.warnings.iter().map(|w| div().child(format!("• {w}")))),
                    ))
                }),
        };

        let passphrase_ok = self.passphrase.read(cx).value().chars().count() >= MIN_PASSPHRASE_LENGTH;
        let footer = match &self.preview {
            None => div().child(
                Button::new("continue-import")
                    .loading(self.previewing)
                    .disabled(self.bundle.is_none() || !passphrase_ok)
                    .on_click(cx.listener(|this, _, window, cx| this.continue_preview(window, cx)))
                    .child("Continue"),
            ),
            Some(_) => div()
                .flex()
                .gap_2()
                .child(
                    Button::new("back-import")
                        .variant(Variant::Outline)
                        .disabled(self.importing)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.preview = None;
                            cx.notify();
                        }))
                        .child("Back"),
                )
                .child(
                    Button::new("confirm-import-project")
                        .loading(self.importing)
                        .disabled(self.server.read(cx).value().is_empty())
                        .on_click(cx.listener(|this, _, window, cx| this.import(window, cx)))
                        .child("Import"),
                ),
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .pr_1()
            .child(body)
            .child(div().flex().justify_end().child(footer))
    }
}
